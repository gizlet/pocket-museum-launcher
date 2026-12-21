"""Check a built release against its declared installation contract."""
import hashlib
import json
from pathlib import Path
import sys
import tomllib
from zipfile import ZipFile

root=Path(__file__).resolve().parent.parent
spec=tomllib.loads((root/'gizlet.toml').read_text())
pkg,=spec['packages']
version=sys.argv[2] if len(sys.argv)>2 else spec['version']
name=f"{spec['id']}-{version}-{pkg['target']}-{pkg['tier']}.gzl"
file=Path(sys.argv[1]) if len(sys.argv)>1 else root/'dist'/name
with ZipFile(file) as archive:
    names=archive.namelist()
    assert len(names)==len(set(names)) and file.name==name
    index=dict((path,digest) for digest,path in (line.split('  ',1) for line in archive.read('CHECKSUMS').decode().splitlines()))
    assert set(index)==set(names)-{'CHECKSUMS'}
    for path,digest in index.items():
        assert hashlib.sha256(archive.read(path)).hexdigest()==digest, path
        assert Path(path).suffix.lower() not in ('.rom','.gb','.gbc','.gba','.nes','.unf','.unif','.fds','.sfc','.smc','.pce','.ws','.wsc','.zip')
    m=json.loads(archive.read('manifest.json'))
    assert m['schema']==3 and m['version']==version
    for key in ['id','name','kind','category','runtime','platform','permissions']:
        assert m[key]==spec[key],key
    for key in ('target','tier','entry'):
        assert m[key]==pkg[key],key
    assert sorted(m['permissions'])==['apps.launch','apps.read','status.read','system.open']
    assert archive.getinfo(m['entry']).external_attr>>16 & 0o111
    elf=archive.read(m['entry'])
    assert elf[:6]==b'\x7fELF\x02\x01' and int.from_bytes(elf[18:20],'little')==183
    assert b'libraylib.so.600\0' in elf
    assert archive.read('licenses/UNICODE-LICENSE.txt')==(root/'src/index/UNICODE-LICENSE.txt').read_bytes()
    assert archive.read(m['icon'])==(root/spec['icon']).read_bytes()
    for language,path in spec['about'].items():
        assert archive.read('about/'+language+'.md')==(root/path).read_bytes()
    for path in spec['screenshots']:
        assert archive.read('screenshots/'+Path(path).name)==(root/path).read_bytes()
    for path in (root/'assets').rglob('*'):
        if path.is_file():
            assert archive.read(path.relative_to(root).as_posix())==path.read_bytes()
print(f'{file.name}: verified {len(index)} entries, ARM64, Runtime 1, artwork and permissions')
