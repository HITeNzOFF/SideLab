import tkinter as tk
from pathlib import Path
import time,os,json,fcntl,re
from datetime import datetime

home=Path.home()
folder=home/'.local/lab'

root=tk.Tk()
root.title('Lab desktop')
root.attributes('-type','desktop')
scale=min(root.winfo_screenwidth()/1600,root.winfo_screenheight()/900)
root.geometry(f'{round(1600*scale)}x{round(900*scale)}+0+0')
bg,ink,muted,rule,accent,green,red='#0e0f11','#e3e5e9','#a1a5ae','#2b2d32','#b4bbf7','#91c9ac','#f09d97'
custom=os.getenv('SIDELAB_ACCENT','')
if re.fullmatch(r'#[0-9a-fA-F]{6}',custom):
    accent=custom
c=tk.Canvas(root,bg=bg,highlightthickness=0)
c.pack(fill='both',expand=True)
def txt(x,y,val,size=17,col=ink,weight='normal',anchor='w',tag='base'):
    face='DejaVu Sans Mono' if weight=='mono' else 'Inter Display' if size>21 else 'Inter'
    return c.create_text(x,y,text=val,font=(face,-round(size*scale),'bold' if weight=='bold' else 'normal'),fill=col,anchor=anchor,tags=tag)
def t(*args):return txt(*args,tag='data')
def line(x,y,r,b,col=rule):
    c.create_line(x,y,r,b,fill=col)
def rect(x,y,r,b,rad,fill,edge,tag='base'):
    c.create_polygon(x+rad,y,r-rad,y,r,y,r,y+rad,r,b-rad,r,b,r-rad,b,x+rad,b,x,b,x,b-rad,x,y+rad,x,y,fill=fill,outline=edge,smooth=True,splinesteps=20,tags=tag)
def short(v,n):
    return v if len(v)<=n else v[:n//2-1]+'…'+v[-n//2:]
def dot(x,y,col,tag='base'):
    c.create_oval(x-4,y-4,x+4,y+4,fill=col,outline='',tags=tag)
for j in range(3):
    x=79+j*9
    c.create_line(x,63,x+9,43,fill=['#777b92','#afb6de','#e4e6f4'][j],width=5,capstyle='round')
txt(133,53,'SideLab',24,ink,'bold')
line(276,42,276,65)
dot(309,54,green)
txt(328,54,'Debian 13',16,muted)
clock=txt(1524,53,'',17,ink,'normal','e')
rect(76,108,1524,820,22,'#17181b','#34353b')
rect(77,109,1523,238,21,'#1c1d21','')
c.create_rectangle(77,202,1523,238,fill='#1c1d21',outline='')
line(77,238,1523,238,'#37383e')
line(1055,239,1055,820)
txt(119,288,'Task log',21,ink,'bold')

line(1096,528,1480,528)
txt(1096,572,'Guest resources',19,ink,'bold')
txt(1096,628,'CPU',16,muted)
txt(1096,715,'Memory',16,muted)
cpu=txt(1480,628,'',16,ink,'mono','e')
ram=txt(1480,715,'',16,ink,'mono','e')
line(1096,681,1480,681)
line(1096,768,1480,768)

history=[[],[]]
def chart(idx,v):
    tag='chart'+str(idx)
    c.delete(tag)
    points=history[idx]
    points.append(max(0,min(1,v)))
    del points[:-96]
    for i,val in enumerate(reversed(points)):
        x=1478-4*i
        y=679+87*idx
        c.create_line(x,y,x,y-2-29*val,width=2,fill=('#929aca','#89969e')[idx],tags=tag)
    c.scale(tag,0,0,scale,scale)
txt(78,862,'/lab report',16,accent,'mono')

txt(257,862,'/lab history',16,muted,'mono')

txt(1524,862,'Resource usage over 48 s',15,muted,'normal','e')
c.scale('all',0,0,scale,scale)
def duration(seconds):
    m,sec=divmod(max(0,int(seconds)),60)
    return f'{m//60}:{m%60:02}:{sec:02}' if m>=60 else f'{m:02}:{sec:02}'

def recent():
    for path in sorted((folder/'history').glob('*.json'),reverse=True)[:5]:
        try:
            item=json.loads(path.read_text())
            if item.get('start')!=snapshot.get('start'):yield item
        except (ValueError,OSError):pass

def draw(s):
    c.delete('data')
    status=s.get('status','idle')
    label,col={'idle':('Idle',muted),'running':('Running',accent),'ok':('Completed',green),'error':('Failed',red),'skip':('Files skipped',accent),'empty':('No files',accent),'stop':('Stopped',red)}[status]
    name=s.get('project','SideLab')
    t(117,158,short(name,40),34,ink,'bold')
    task=s.get('task','No active tasks')
    t(119,203,short(s.get('profile','Debian')+'   /   '+task,72),17,muted)
    rect(1321,151,1480,194,22,{'ok':'#21332d','error':'#382627'}.get(status,'#2b2d36'),'', 'data')
    dot(1341,173,col,'data')
    t(1357,173,label,16,col)
    if s.get('start'):
        running=status=='running'
        end=time.time() if running else s.get('end',s['start'])
        t(1275,158,duration(end-s['start']),24,ink,'mono','e')
        detail='Duration'
        if running:
            delay=max(0,int(end-s.get('end',s['start'])))
            detail=f'No output for {duration(delay)}' if delay>=3 else 'Active'
        t(1275,199,detail,15,muted,'normal','e')
    if s.get('count'):
        ratio=min(1,s['done']/s['count'])
        if ratio:
            c.create_line(78,238,78+1444*ratio,238,width=3,fill=col,tags='data')
        t(1096,288,'Changes',21,ink,'bold')
        t(1010,288,f"Files   {s['done']} / {s['count']}      Skipped   {s['skip']}      Errors   {s['errors']}",16,muted,'normal','e')
    elif s.get('start'):
        stamp=datetime.fromtimestamp(s['start']).strftime('Started at %H:%M:%S')
        for _,_,msg in reversed(s.get('lines',[])):
            step=re.match(r'^\s*(?:(?:Step|Этап)\s+)?(\d{1,7})\s*/\s*(\d{1,7})(?:\s|$)',msg)
            if step and 0<int(step[1])<=int(step[2]):
                n,total=map(int,step.groups())
                ratio=n/total
                c.create_line(78,238,78+1444*ratio,238,width=4,fill=col,tags='data')
                stamp=f'Step {n} of {total}      {ratio:.0%}      '+stamp
                break
        else:
            if s.get('output'):stamp=f"Lines: {s['output']}      "+stamp
        t(1010,288,stamp,16,muted,'normal','e')
    issues=s.get('issues',[])
    rows=s.get('lines',[])
    y=348
    if issues:
        rect(112,329,1012,400,10,'#302224','','data')
        t(131,350,short(issues[0][0],70),16,red,'bold')
        t(131,378,short(issues[0][1],83),16,ink)
        y=436
    if not rows:t(119,y,'Output will appear when the next task starts.',17,muted)
    for stamp,kind,msg in rows[-(9 if issues else 11):]:
        t(119,y,stamp,15,muted,'mono')
        color={'ok':green,'error':red,'skip':accent}.get(kind,muted)
        t(222,y,{'ok':'✓','error':'!','skip':'–'}.get(kind,'›'),17,color,'mono')
        t(253,y,short(msg,74),16,red if kind=='error' else ink,'mono')
        y+=42
    if not s.get('count'):
        t(1096,288,'Recent tasks',21,ink,'bold')
        if draw.started!=s.get('start'):
            draw.started=s.get('start')
            draw.history=list(recent())
        for i,item in enumerate(draw.history):
            y=348+i*37
            stamp=datetime.fromtimestamp(item['start']).strftime('%H:%M')
            dot(1100,y,{'ok':green,'error':red}.get(item['status'],accent),'data')
            t(1118,y,stamp,15,muted,'mono')
            t(1190,y,short(item.get('task',''),24),15,ink)
        return
    changes=s.get('changes',[])
    t(1480,288,str(len(changes)),17,muted,'mono','e')
    if not changes:t(1096,348,'Initial project snapshot' if s.get('baseline') else 'No entries',17,muted)
    for i,(kind,path) in enumerate(changes[:5]):
        y=348+i*37
        t(1096,y,kind,18,{'+':green,'−':red,'~':accent}[kind],'mono')
        t(1127,y,short(path,34),16,ink,'mono')
draw.started=0
draw.history=[]
def cpu_ticks():
    n=list(map(int,Path('/proc/stat').read_text().splitlines()[0].split()[1:9]))
    return sum(n),sum(n[3:5])
prev=cpu_ticks()
lock=open(home/'.codex-input.lock','a')
snapshot={}
last=None
def update():
    global prev,last,snapshot
    now=datetime.now()
    c.itemconfigure(clock,text=now.strftime('%d.%m.%Y    %H:%M'))
    total,idle=cpu_ticks()
    load=max(0,1-(idle-prev[1])/max(1,total-prev[0]))
    prev=total,idle
    mem={l.split()[0]:int(l.split()[1]) for l in Path('/proc/meminfo').read_text().splitlines()}
    used=mem['MemTotal:']-mem['MemAvailable:']
    chart(0,load)
    chart(1,used/mem['MemTotal:'])
    c.itemconfigure(cpu,text=f'{load:.0%}')
    c.itemconfigure(ram,text=f"{used/1048576:.2f} / {mem['MemTotal:']/1048576:.2f} GiB")
    try:
        fcntl.flock(lock,fcntl.LOCK_EX|fcntl.LOCK_NB)
        fcntl.flock(lock,fcntl.LOCK_UN)
        busy=False
    except BlockingIOError:busy=True
    p=folder/'current.json'
    try:
        stamp=p.stat().st_mtime_ns
        if stamp!=last:
            snapshot=json.loads(p.read_text())
            last=stamp
    except (OSError,ValueError):pass
    s=snapshot.copy()
    if s.get('status')=='running' and not Path(f"/proc/{s['pid']}").exists():s['status']='stop'
    if busy and s.get('status')!='running' and time.time()-s.get('end',0)>1:
        try:title=(home/'.lab-task').read_text().strip()
        except OSError:title=''
        s=dict(task=title,status='running',project='SideLab')
    if s.get('status')=='running':s['tick']=int(time.time())
    if s!=update.previous:
        draw(s)
        c.scale('data',0,0,scale,scale)
        update.previous=s
    root.after(500,update)
update.previous=None
update()
root.mainloop()
