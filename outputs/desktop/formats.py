import re,zlib
from pathlib import Path
from collections import Counter

def table(data):
    text=data.decode('utf-16' if data.startswith((b'\xff\xfe',b'\xfe\xff')) else 'utf-8-sig')
    rows={}
    for i,line in enumerate(text.splitlines(),1):
        if not line.strip() or line.lstrip().startswith((';','#','//')):continue
        key,tab,value=line.partition('\t')
        if not key.strip() or not tab or not value.strip() or '\ufffd' in line or '\x00' in line:
            raise ValueError(f'Некорректная строка {i}')
        if key in rows:raise ValueError(f'Дубликат ключа {key}')
        rows[key]=Counter(re.findall(r'\{[^}]*\}|<[^>]*>|%(?:\d+\$)?[.\d]*[sdifuxX]',value))
    if not rows:raise ValueError('Пустая таблица перевода')
    return rows

def compare(src,dst):
    missing=src.keys()-dst.keys()
    if missing:raise ValueError('Нет ключей: '+', '.join(sorted(missing)[:4]))
    for key in src:
        if src[key]!=dst[key]:raise ValueError(f'Подстановки отличаются: {key}')
    return f'Сверено ключей: {len(src)} · дополнительных: {len(dst)-len(src)}'

def binary(name,data,size):
    if Path(name).suffix.lower()=='.dll':
        offset=int.from_bytes(data[60:64],'little')
        if data[:2]!=b'MZ' or offset<64 or offset+24>len(data) or data[offset:offset+4]!=b'PE\x00\x00':
            raise ValueError('Нет корректного заголовка PE')
        if not int.from_bytes(data[offset+22:offset+24],'little') & 0x2000:raise ValueError('Нет признака DLL')
        machine=int.from_bytes(data[offset+4:offset+6],'little')
        return 'PE · '+{34404:'x64',332:'x86',43620:'ARM64'}.get(machine,hex(machine))
    length=int.from_bytes(data[4:8],'little')
    if len(data)<12 or data[:3] not in (b'FWS',b'CWS',b'ZWS') or length<13 or not data[3]:
        raise ValueError('Неверный заголовок SWF')
    if data[:3]==b'FWS' and length!=size:raise ValueError('Неверная длина SWF')
    if data[:3]==b'CWS':
        if length>32*1024**2:raise OverflowError('SWF превышает предел распаковки')
        stream=zlib.decompressobj()
        try: body=stream.decompress(data[8:],length-7)
        except zlib.error as exc:raise ValueError('Повреждён поток SWF') from exc
        if not stream.eof or len(body)!=length-8:raise ValueError('Несовпадение длины SWF')
    return f'{data[:3].decode()} v{data[3]}' + (' · только заголовок' if data[:3]==b'ZWS' else '')
