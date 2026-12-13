import sys,subprocess as sp,os,json,time,base64
from pathlib import Path
wm=str(Path.home()/'.local/lab/wine/usr/bin/wmctrl')
def output(*args):
    return sp.check_output(args,text=True,timeout=5).strip()
def x(*args):
    return output('xdotool',*map(str,args))
def windows():
    for line in output(wm,'-lpGx').splitlines():
        p=line.split(None,9)
        if len(p)>=9:
            yield dict(id=p[0],pid=int(p[2]),app=p[7],title=p[9] if len(p)>9 else '',size=p[5:7])
def target():
    w=next((v for v in windows() if int(v['id'],16)==wid and v['pid']==pid),None)
    if not w or pid<=1 or not Path(f'/proc/{pid}').exists():raise ValueError('Window or PID changed')
    return w
def focus():
    if int(x('getactivewindow'))!=wid:raise RuntimeError('Focus changed')
def point(xpos,ypos):
    a,b=int(xpos),int(ypos)
    w,h=map(int,target()['size'])
    if not (0<=a<w and 0<=b<h):raise ValueError('Outside window')
    x('mousemove','--window',wid,a,b)
    if f'WINDOW={wid}' not in x('getmouselocation','--shell').splitlines():
        # Openbox may report the window frame instead of the client.
        import ctypes as ct
        lib=ct.CDLL('libX11.so.6')
        lib.XOpenDisplay.restype=ct.c_void_p
        d=ct.c_void_p(lib.XOpenDisplay(None))
        if not d:raise RuntimeError('No X display')
        try:
            root=lib.XDefaultRootWindow(d)
            node=root
            while node and node!=wid:
                vals=[ct.c_ulong() for _ in range(7)]
                if not lib.XQueryPointer(d,node,*map(ct.byref,vals)):break
                node=vals[1].value
            if node!=wid:raise RuntimeError('Point is obstructed')
        finally:lib.XCloseDisplay(d)
    focus()
def tree():
    import gi
    gi.require_version('Atspi','2.0')
    from gi.repository import Atspi as A
    def children(obj):
        for i in range(min(obj.get_child_count(),200)):
            yield obj.get_child_at_index(i)
    for app in children(A.get_desktop(0)):
        if app.get_process_id()!=pid:continue
        matches=[o for o in children(app) if o.get_name()==target()['title']]
        if len(matches)!=1:continue
        stack=matches
        for _ in range(300):
            if not stack:return
            n=stack.pop()
            pos=n.get_extents(A.CoordType.WINDOW) if n.get_component_iface() else None
            print(json.dumps([n.get_role_name(),n.get_name(),[pos.x,pos.y,pos.width,pos.height] if pos else None,n.get_state_set().contains(A.StateType.CHECKED)],ensure_ascii=False))
            stack.extend(reversed(list(children(n))))
        return
    print('No matching AT-SPI tree')
def snap():
    focus()
    png=sp.check_output(['scrot','-w',str(wid),'-o','-'],timeout=5)
    focus()
    target()
    if not png.startswith(b'\x89PNG'):raise ValueError('Capture failed')
    print(base64.b64encode(png).decode())
action,*args=sys.argv[1:]
if action=='list':
    print(json.dumps(list(windows()),ensure_ascii=False))
    sys.exit()
wid,pid=int(args.pop(0),0),int(args.pop(0))
w=target()
if action=='tree':tree()
elif action=='watch':
    for _ in range(min(60,max(1,int(args[0])))):
        try:w=target()
        except ValueError:
            print('Window closed or replaced')
            break
        print(time.strftime('%T'),w['title'],Path(f'/proc/{pid}/stat').read_text().rsplit(')',1)[1].split()[0],flush=True)
        time.sleep(1)
elif action=='close':
    output(wm,'-ic',hex(wid))
else:
    x('windowactivate','--sync',wid)
    target()
    focus()
    if action=='click':
        point(*args)
        x('click',1)
    elif action=='scroll':
        point(*args[:2])
        n=int(args[2])
        if not 1<=abs(n)<=20:raise ValueError('Use 1 to 20 steps')
        x('click','--repeat',abs(n),4 if n>0 else 5)
    elif action=='drag':
        point(*args[:2])
        x('mousedown',1)
        try:point(*args[2:])
        finally:x('mouseup',1)
    elif action=='type':
        x('type','--delay',1,'--',args[0])
    elif action=='key':x('key','--',args[0])
    elif action not in ('focus','shot'):raise ValueError('Unknown action')
    time.sleep(.15)
    snap()
