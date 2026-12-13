import formats,hashlib,sys
full="--full" in sys.argv
samples=[]
import json,time,base64,re,subprocess,os
from pathlib import Path
from xml.etree import ElementTree as ET
from datetime import datetime
from zoneinfo import ZoneInfo
root=Path.home()/'.local/lab'
local=sys.argv[1]=='local'
if local:
    root=Path(sys.argv[2])
    root.mkdir(parents=True,exist_ok=True)
    tz=None
else:
    import panel
    tz=ZoneInfo('Asia/Yakutsk')
start=time.time()
state=dict(project='Codex Lab',profile='Debian',status='running',task='Подготовка',errors=0,skip=0,
           count=0,done=0,changes=[],issues=[],lines=[],start=start,pid=os.getpid())
last=0
def save(force=False):
    global last
    now=time.time()
    if not force and now-last<.15:return
    last=now
    state['end']=now
    p=root/'current.tmp'
    p.write_text(json.dumps(state,ensure_ascii=False))
    p.replace(root/'current.json')
def log(msg,kind='info'):
    msg=re.sub(r'[\x00-\x1f]',' ',msg).strip()
    if kind!='progress' and (full or sys.argv[1]=='host'):print(msg,flush=True)
    elif kind=='progress':pass
    elif kind in ('skip','error') or (sys.argv[1]=='live' and re.search(r'(?i)\b(error|fatal|failed|warning|exception|ошибка|предупреждение)\b',msg)):
        if len(samples)<5 and msg[:200] not in samples:samples.append(msg[:200])
    state['lines']=(state['lines']+[[datetime.now(tz).strftime('%H:%M:%S'),kind,msg[:240]]])[-16:]
    save(len(state["lines"])<=3)
def check(name,data):
    suffix=Path(name).suffix.lower()
    if suffix=='.xml':
        if b'<!DOCTYPE' in data.upper(): raise ValueError('DTD не поддерживается')
        ET.fromstring(data)
    elif suffix=='.json':
        json.loads(data,parse_constant=lambda value: (_ for _ in ()).throw(ValueError('Недопустимое число')))
    elif suffix=='.psc':
        text=data.decode('utf-8-sig',errors='replace')
        header=re.search(r'(?im)^\s*scriptname\s+([^\s;]+)',re.sub(r';/.*?/;','',text,flags=re.S))
        if not header:raise ValueError('Отсутствует Scriptname')
        if header[1].split(':')[-1].casefold()!=Path(name).stem.casefold(): raise ValueError('Scriptname отличается от имени файла')
    elif suffix in ('.esp','.esm','.esl'):
        if len(data)!=24 or data[:4]!=b'TES4':raise ValueError('Нет полного заголовка TES4')
    else: raise ValueError('Неизвестный формат')
def scan():
    header=json.loads(sys.stdin.readline())
    if not re.fullmatch('[A-F0-9]{64}',header['id']):raise ValueError('Неверный ID проекта')
    state.update(project=header['project'],profile=header['profile'],task='Проверка файлов',count=header['count'])
    manifest=root/('index-'+header['id']+'.json')
    prev=json.loads(manifest.read_text()) if manifest.exists() else None
    cache=manifest.with_suffix('.cache')
    version=hashlib.sha256(Path(__file__).read_bytes()+Path(formats.__file__).read_bytes()).hexdigest()
    try:old=json.loads(cache.read_text())
    except (OSError,ValueError):old={}
    passed={}
    state['cached']=0
    current={}
    log(f"Файлов в выборке: {header['count']}")
    if not header['count']:
        log('Поддерживаемые файлы не найдены','skip')
        state['status']='empty'
        return
    for line in sys.stdin:
        entry=json.loads(line)
        name=entry['path']
        current[name]=entry.get('hash')
        if prev is not None and (name not in prev or prev[name]!=current[name]):
            state['changes'].append(['+' if name not in prev else '~',name])
        state['done']+=1
        if entry.get('skip'):
            state['skip']+=1
            log(name+' · '+entry['skip'],'skip')
            continue
        key=hashlib.sha256((version+line).encode()).hexdigest()
        if not full and old.get(name)==key:
            passed[name]=key
            state['cached']+=1
            continue
        try:
            data=base64.b64decode(entry['data'],validate=True)
            suffix=Path(name).suffix.lower()
            note=''
            if suffix=='.txt':
                rows=formats.table(data)
                if 'reference' in entry:
                    note=formats.compare(formats.table(base64.b64decode(entry['reference'],validate=True)),rows)
                else:
                    note=f'Ключей: {len(rows)} · без сверки'
                    if name.lower().endswith('_russian.txt'):
                        state['skip']+=1
                        log(name+' · '+note,'skip')
                        continue
            elif suffix in ('.swf','.dll'):note=formats.binary(name,data,entry['size'])
            else:check(name,data)
        except OverflowError as e:
            state['skip']+=1
            log(name+' · '+str(e),'skip')
        except (ValueError,ET.ParseError,RecursionError,LookupError) as e:
            state['errors']+=1
            state['issues'].append([name,str(e)[:160]])
            log(name+' · '+str(e),'error')
        else:
            passed[name]=key
            log(name+(' · '+note if note else ''),'ok')
    if len(current)!=header['count']:raise ValueError('Передача прервана')
    if prev is not None:state['changes'].extend(['−',n] for n in sorted(prev.keys()-current.keys()))
    state['baseline']=prev is None
    tmp=manifest.with_suffix('.tmp')
    tmp.write_text(json.dumps(current))
    tmp.replace(manifest)
    tmp.write_text(json.dumps(passed))
    tmp.replace(cache)
    for kind,name in (state['changes'] if full else state['changes'][:4]):
        print(kind,name,flush=True)
    state['status']='error' if state['errors'] else 'skip' if state['skip'] else 'ok'
    if not full:print(f"changes={len(state['changes'])} cached={state['cached']} baseline={int(prev is None)}")
    log('Первый снимок' if prev is None else f"Изменений: {len(state['changes'])}")
    log(f"Проверено: {state['done']-state['skip']}   Ошибок: {state['errors']}   Пропущено: {state['skip']}",state['status'])
def host():
    state.update(project=base64.b64decode(sys.argv[2]).decode(),profile='Windows',task=base64.b64decode(sys.argv[3]).decode())
    log(state['task'])
    for line in sys.stdin:
        item=json.loads(line)
        if 'progress' in item:
            state['output']=item['progress']
            log(item.get('text') or f"Получено строк: {item['progress']}",'progress')
            continue
        if 'exit' in item:
            state['status']='error' if item['exit'] else 'ok'
            state['errors']=int(bool(item['exit']))
            log('Код завершения: '+str(item['exit']),state['status'])
            return
        text=item['line']
        summary=re.fullmatch(r'lines=(\d+) errorLines=(\d+) warningLines=(\d+)',text)
        if summary:
            state['output']=int(summary[1])
            text=f'Строк: {summary[1]}   ·   С ошибками: {summary[2]}   ·   С предупреждениями: {summary[3]}'
        elif any(kind=='progress' and msg==text for _,kind,msg in state['lines']):
            print(text,flush=True)
            continue
        log(text)
    raise RuntimeError('Поток остановлен до завершения задания')
def live():
    state['task']=base64.b64decode(sys.argv[2]).decode()
    log(state['task'])
    with subprocess.Popen(['bash','-o','pipefail','-c',base64.b64decode(sys.argv[3]).decode()],stdout=subprocess.PIPE,stderr=subprocess.STDOUT,text=True,errors='replace') as proc:
        for i,line in enumerate(proc.stdout,1):
            state['output']=i
            log(line)
    state['status']='error' if proc.returncode else 'ok'
    state['errors']=int(bool(proc.returncode))
    log('Код завершения: '+str(proc.returncode),state['status'])
if not local:
    panel.reveal()
    panel.archive()
try:
    if sys.argv[1]=='live':live()
    elif sys.argv[1]=='host':host()
    else:scan()
except Exception as exc:
    state['status']='error'
    state['errors']+=1
    log(str(exc),'error')
finally:
    save(True)
    if not full and sys.argv[1]!='host':
        for msg in samples:print(msg)
        if sys.argv[1]=='live' and len(state['lines'])>2:
            print(state['lines'][-2][2])
        if state['lines'] and state['lines'][-1][2] not in samples:print(state['lines'][-1][2])
sys.exit({'ok':0,'error':1,'empty':2,'skip':3}[state['status']])








