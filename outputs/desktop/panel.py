import json,subprocess
from pathlib import Path

root=Path.home()/'.local/lab'
def reveal():
    # Withdraw only our terminal so Openbox cannot restore it over a report.
    windows=subprocess.run(['xdotool','search','--classname','^labterm$'],capture_output=True,text=True)
    for window in windows.stdout.split():
        subprocess.run(['xdotool','windowunmap',window],timeout=3,check=True)

def archive():
    current=root/'current.json'
    if not current.exists(): return
    report=json.loads(current.read_text())
    if report['status']=='running':return
    path=root/'history'
    path.mkdir(mode=0o700,exist_ok=True)
    dest=path/f"{int(report['start']*1000000)}.json"
    if not dest.exists():dest.write_text(json.dumps(report,ensure_ascii=False))
    for old in sorted(path.glob('*.json'))[:-20]:old.unlink()

if __name__=='__main__':
    import sys
    reveal()
    if sys.argv[1]=='history':
        archive()
        print(json.dumps([json.loads(f.read_text()) for f in sorted((root/'history').glob('*.json'),reverse=True)],ensure_ascii=False))
    else:print((root/'current.json').read_text())

