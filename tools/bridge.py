"""Package only the migration to the new repository. Requires Python and Node.js."""
from pathlib import Path
import hashlib,struct,subprocess,base64,zipfile,json,sys
root=Path('questlens')
old=root/'QuestLens-0.3.1-Windows-x64.zip'
if hashlib.sha256(old.read_bytes()).hexdigest()!='38093f203f273a8df58cda163fd7d902b9ffad25a04156f5cbcf52b6a19a0937':
    raise ValueError('Unexpected 0.3.1 distribution')
with zipfile.ZipFile(old) as archive:
    files={p:archive.read(p) for p in archive.namelist()}
b=bytearray(files['QuestLens.exe'])
def change(x,y):
    assert len(x)==len(y) and b.count(x)==1,x
    i=b.index(x)
    b[i:i+len(x)]=y
change(b"Zinit-mid/TayCamViet/main/questlens'",b"Zinit-mid/QuestLens/main/questlens' ")
change(b'Desktop-0.3.1',b'Desktop-0.3.2')
change(b'QL_CURRENT0.3.1QL_EXE',b'QL_CURRENT0.3.2QL_EXE')
assert b.count('0.3.1'.encode('utf-16le'))==4
b=b.replace('0.3.1'.encode('utf-16le'),'0.3.2'.encode('utf-16le'))
change(bytes.fromhex('bd04effe0000010003000000000001000300000000000100'),bytes.fromhex('bd04effe0000010003000000000002000300000000000200'))
def brotli(fn,data):
    return subprocess.run(['node','-e',f"process.stdout.write(require('zlib').brotli{fn}Sync(require('fs').readFileSync(0)))"],input=data,stdout=subprocess.PIPE,check=True).stdout
pos=425955+6310804
size=425955+6396648
length=struct.unpack_from('<Q',b,size)[0]
original=brotli('Decompress',b[pos:pos+length])
if '--extract' in sys.argv:
    Path('recovered').mkdir(exist_ok=True)
    Path('recovered/desktop.js').write_bytes(original)
    Path('recovered/mobile.html').write_bytes(b[b.rfind(b'<!doctype html>'):b.rfind(b'</html>')+7])
assert original==Path('recovered/desktop.js').read_bytes()
assert Path('recovered/mobile.html').read_bytes() in b
updated=original.replace(b'0.3.1',b'0.3.2')
assert updated!=original
digest=lambda data:base64.b64encode(hashlib.sha256(data).digest())
change(digest(original),digest(updated))
packed=brotli('Compress',updated)
assert len(packed)<=85753 and not any(b[pos+length:pos+len(packed)])
b[pos:pos+len(packed)]=packed
struct.pack_into('<Q',b,size,len(packed))
assert brotli('Decompress',b[pos:pos+len(packed)])==updated
assert b'raw.githubusercontent.com/Zinit-mid/QuestLens/main/questlens' in b
assert b'Zinit-mid/TayCamViet/main/questlens' not in b
files['QuestLens.exe']=bytes(b)
for p in ['README.md','HUONG-DAN.md']:
    files[p]=files[p].replace(b'0.3.1',b'0.3.2')
files['HUONG-DAN.md']=files['HUONG-DAN.md'].replace(b'\n', '\n\nBản 0.3.2 nhận cập nhật từ https://github.com/Zinit-mid/QuestLens. Tiếp tục mở QuestLens.exe như trước.\n'.encode(),1)
out=root/'QuestLens-0.3.2-Windows-x64.zip'
with zipfile.ZipFile(out,'w') as archive:
    for name,data in sorted(files.items()):
        archive.writestr(zipfile.ZipInfo(name,(2026,12,19,0,0,0)),data,compress_type=zipfile.ZIP_DEFLATED)
with zipfile.ZipFile(out) as archive:
    assert archive.testzip() is None and archive.read('QuestLens.exe')==b
(root/'HUONG-DAN.md').write_bytes(files['HUONG-DAN.md'])
(root/'update.json').write_text(json.dumps(dict(app='QuestLens',version='0.3.2',sha256=hashlib.sha256(out.read_bytes()).hexdigest()),indent=2)+'\n')
