from pathlib import Path
import hashlib,zipfile,stat,json,re,subprocess
base=Path(__file__).resolve().parents[1]
def digest(b): return hashlib.sha256(b).hexdigest()
def check(ok,msg):
 if not ok:raise ValueError(msg)
module=base/'module'
version=re.search(r'^version=v(.+)$',(module/'module.prop').read_text(),re.M)[1]
entries={p.relative_to(module).as_posix():p.read_bytes() for p in module.rglob('*') if p.is_file() and not p.name.startswith('.')}
from fetch import inputs, PARTS
metadata=json.loads((base/'cache/mobile-core.json').read_text())
entries['bin/easytier-core']=(base/'cache/mobile-core').read_bytes()
check(metadata==dict(**inputs(),binary=digest(entries['bin/easytier-core'])),'mobile core or patch changed, rebuild core')
for k in PARTS: entries['licenses/mobile/'+k]=(base/'core'/k).read_bytes()
entries['bin/easytier-manager']=(base/'target/aarch64-unknown-linux-musl/release/easytier-manager').read_bytes()
for bin in ['bin/easytier-core','bin/easytier-manager']:
 b=entries[bin]
 check(b[:5]==b'\x7fELF\x02' and b[18:20]==b'\xb7\0','unexpected target')
entries['webroot/index.html']=(base/'ui/index.html').read_bytes()
for name in ['index.js','index.css']:entries['webroot/'+name]=(base/'cache/webroot'/name).read_bytes()
entries['licenses/Preact.txt']=(base/'node_modules/preact/LICENSE').read_bytes()
entries['build.json']=json.dumps(dict(name='EasyTier Magisk Module',version=version,core='v2.7.2',mobile_core=metadata,upstream='https://github.com/EasyTier/EasyTier/releases/tag/v2.7.2',sha256={k:digest(v) for k,v in entries.items()}),indent=2).encode()
dest=base/'dist'/f'EasyTier-Magisk-Module-{version}-arm64.zip'
dest.parent.mkdir(exist_ok=True)
with zipfile.ZipFile(dest,'w') as z:
 for name,data in sorted(entries.items()):
  info=zipfile.ZipInfo(name,(2026,1,1,0,0,0))
  info.create_system=3
  info.external_attr=(stat.S_IFREG|(0o755 if name.startswith('bin/') or name.endswith(('.sh','update-binary')) else 0o644))<<16
  z.writestr(info,data,compress_type=zipfile.ZIP_DEFLATED,compresslevel=9)
with zipfile.ZipFile(dest) as z:
 check(z.testzip() is None,'bad ZIP')
 for name in ['module.prop','service.sh','customize.sh','webroot/index.html','META-INF/com/google/android/update-binary','META-INF/com/google/android/updater-script']: check(name in z.namelist(),name)
 for name in z.namelist():
  if name.endswith(('.sh','update-binary')):subprocess.run(['sh','-n'],input=z.read(name),check=True)
line=digest(dest.read_bytes())+'  '+dest.name+'\n'
Path(str(dest)+'.sha256').write_text(line)
print(line)
