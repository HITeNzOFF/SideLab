import base64, hashlib, json, re, shutil, subprocess, sys, tempfile, time
from pathlib import Path

root = Path.home()/'.local/share/codex-lab/win64/drive_c/Lab'
root.mkdir(exist_ok=True)
action, name, payload = sys.argv[1:]
if not re.fullmatch(r'[A-Za-z0-9][A-Za-z0-9_-]{0,63}', name):
    raise ValueError('Invalid app name')
app = root/name
spec = json.loads(base64.b64decode(payload))

def child(folder, relative):
    dest = folder/relative
    if not relative or any(x in relative for x in ('\\', ':')) or dest.resolve() != dest or not dest.is_relative_to(folder) or '..' in dest.parts:
        raise ValueError('Invalid path')
    return dest

if app.is_symlink() or root.is_symlink():
    raise ValueError('Invalid Lab folder')
if action == 'import':
    if app.exists():
        raise FileExistsError('Use a new name to preserve existing files')
    if len(name)>48: raise ValueError('App name too long')
    tmp = Path(tempfile.mkdtemp(dir=root))
    try:
        if spec['size'] + 512*1024**2 > shutil.disk_usage(root).free:
            raise OSError('Insufficient space')
        total = 0
        for i in range(spec['count']):
            path, size = json.loads(input().rstrip("\r"))
            dest = child(tmp, path)
            dest.parent.mkdir(parents=True, exist_ok=True)
            digest = hashlib.sha256()
            with dest.open('xb') as f:
                while f.tell() < size:
                    chunk = base64.b64decode(input().rstrip("\r"), validate=True)
                    if not chunk or f.tell()+len(chunk)>size:
                        raise ValueError('Invalid block')
                    f.write(chunk)
                    digest.update(chunk)
            if digest.hexdigest() != input().rstrip("\r").lower():
                raise ValueError('Checksum mismatch')
            total += size
        if input().rstrip("\r") != 'END' or total != spec['size']:
            raise ValueError('Incomplete copy')
        tmp.rename(app)
        print(json.dumps(dict(app=name, verified=spec['count'], bytes=total)))
    finally:
        if tmp.exists():
            shutil.rmtree(tmp)
elif action == 'run':
    exe = child(app, spec['exe'])
    if exe.suffix.lower() != '.exe' or not exe.is_file():
        raise ValueError('Missing EXE')
    with exe.open('rb') as f:
        if f.read(2) != b'MZ':
            raise ValueError('Invalid EXE')
        f.seek(60)
        f.seek(int.from_bytes(f.read(4),'little'))
        if f.read(6) != b'PE\x00\x00\x64\x86':
            raise ValueError('Expected Windows x64')
    runs = Path.home()/'.local/lab/runs'
    runs.mkdir(exist_ok=True)
    job = Path(tempfile.mkdtemp(prefix=name+'-',dir=runs))
    with (job/'output.log').open('wb') as log:
        proc = subprocess.Popen(['/bin/sh','-c','result=$1; shift; "$@"; code=$?; echo "$code" > "$result.tmp"; mv "$result.tmp" "$result"', 'lab', str(job/'exit'), str(Path.home()/'.local/bin/lab-wine'), './'+exe.name, *spec['args']], cwd=exe.parent, stdin=subprocess.DEVNULL, stdout=log, stderr=log, start_new_session=True)
    (job/'pid').write_text(str(proc.pid))
    print(json.dumps(dict(job=job.name, pid=proc.pid)))
elif action in ('status','wait'):
    job = Path.home()/'.local/lab/runs'/name
    pid = int((job/'pid').read_text())
    while True:
        if (job/'exit').exists():
            print(json.dumps(dict(job=name, state='finished', exit=int((job/'exit').read_text()))))
            break
        if not Path(f'/proc/{pid}').exists():
            raise RuntimeError('No exit record')
        if action == 'status':
            print(json.dumps(dict(job=name, state='running')))
            break
        time.sleep(2)


