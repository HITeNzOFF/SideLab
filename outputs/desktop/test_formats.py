import formats,zlib
def rejects(fn,*args):
    try:fn(*args)
    except ValueError:return
    raise AssertionError('Expected failure')
src=formats.table('$k\tHello {0} %s <b>'.encode('utf-16'))
assert formats.compare(src,formats.table('$k\tПривет {0} %s <b>'.encode()))
rejects(formats.table,b'$k\ta\n$k\tb')
rejects(formats.table,b'$k\t')
rejects(formats.compare,src,formats.table(b'$k\tNo placeholders'))
rejects(formats.compare,src,formats.table(b'$x\tOther'))
rejects(formats.binary,'x.dll',b'MZ',2)
data=b'CWS\x0f'+(20).to_bytes(4,'little')+zlib.compress(b'123456789012')
assert formats.binary('x.swf',data,len(data))=='CWS v15'
rejects(formats.binary,'x.swf',data[:-1],len(data)-1)
print('TXT, DLL, SWF tests passed')
