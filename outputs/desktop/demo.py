import time, hashlib, gzip, base64, json, zlib
names=["SHA-256 checksum","UTF-8 validation","JSON validation","Gzip compression","Base64 encoding","Data comparison"]
start=time.monotonic()
for done in range(24):
    b=("Lab • "+str(done)).encode()*256
    checks=[lambda:hashlib.sha256(b).digest()==hashlib.new("sha256",b).digest(),lambda:b.decode().encode()==b,lambda:json.loads(json.dumps(b.decode())).encode()==b,lambda:gzip.decompress(gzip.compress(b))==b,lambda:base64.b64decode(base64.b64encode(b))==b,lambda:zlib.decompress(zlib.compress(b))==b]
    if not checks[done//4]():raise RuntimeError("Check failed")
    done+=1
    print(f"{done:02} / 24   {names[(done-1)//4]}   ✓",flush=True)
    time.sleep(max(0,start+5*done-time.monotonic()))
