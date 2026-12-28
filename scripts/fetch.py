"""Build the ARM64 core from verified upstream source and the mobile patch."""
from pathlib import Path
import hashlib
import json
import os
import re
import shutil
import subprocess
import tempfile
import urllib.request

BASE = Path(__file__).resolve().parents[1]
CACHE = BASE / 'cache'
COMMIT = '2d5d1c9ee8538dbed4e3111f4f19e73a279a7d3c'
SOURCE = '7e6201bbe478aeeb7729338ebc571dbc19a9e6475a1de3fdd727f49ea485141c'
ARCH = 'aarch64-unknown-linux-musl'
PARTS = ['mobile.patch', 'mobile_power.rs']
def digest(p):
    return hashlib.sha256(p.read_bytes()).hexdigest()

def inputs():
    return dict(commit=COMMIT, source=SOURCE, patch={k:digest(BASE/'core'/k) for k in PARTS})

def build():
    CACHE.mkdir(exist_ok=True)
    archive = CACHE / 'easytier-272.tar.gz'
    if not archive.exists():
        with urllib.request.urlopen('https://codeload.github.com/EasyTier/EasyTier/tar.gz/'+COMMIT,timeout=120) as src:
            data = src.read()
        if hashlib.sha256(data).hexdigest()!=SOURCE:
            raise ValueError('unexpected source archive')
        archive.write_bytes(data)
    if digest(archive)!=SOURCE:
        raise ValueError('source SHA-256 mismatch')
    run=lambda args, **kw: subprocess.run(args,check=True,**kw)
    env=os.environ.copy()
    env.update(CARGO_PROFILE_RELEASE_LTO='off', CARGO_PROFILE_RELEASE_CODEGEN_UNITS='16',
               CARGO_PROFILE_RELEASE_OPT_LEVEL='s', CARGO_PROFILE_RELEASE_STRIP='symbols',
               CARGO_TARGET_AARCH64_UNKNOWN_LINUX_MUSL_LINKER='rust-lld',
               ZIG_GLOBAL_CACHE_DIR=str(CACHE/'zig-cache'), RUSTUP_TOOLCHAIN='stable')
    info=subprocess.check_output(['zig','env'],text=True)
    inc=Path(re.search(r'lib_dir.*?"([^"]+)"',info)[1])/'libc/include'
    env['BINDGEN_EXTRA_CLANG_ARGS_aarch64_unknown_linux_musl']=' '.join(
        '-isystem '+str(inc/i) for i in ['aarch64-linux-musl','generic-musl','aarch64-linux-any','any-linux-any'])
    for tool in ['cc','ar']:
        env[tool.upper()+'_aarch64_unknown_linux_musl']=str(BASE/'scripts'/(tool+'-musl'))
    target=CACHE/'core-target'
    with tempfile.TemporaryDirectory(dir=CACHE) as tmp:
        root=Path(tmp)
        run(['tar','-xzf',str(archive),'--strip-components','1'],cwd=root)
        run(['patch','-p1','-i',str(BASE/'core/mobile.patch')],cwd=root)
        shutil.copyfile(BASE/'core/mobile_power.rs',root/'easytier-core/src/mobile_power.rs')
        run(['rustc','--edition','2024','--test','core/mobile_power.rs','-o',str(root/'power-test')],cwd=BASE)
        run([str(root/'power-test')])
        run(['cargo','build','--locked','--release','--target',ARCH,'-p','easytier','--bin','easytier-core',
             '--features','mimalloc','--target-dir',str(target)],cwd=root,env=env)
        shutil.copyfile(target/ARCH/'release/easytier-core',CACHE/'mobile-core')
        (CACHE/'mobile-core.json').write_text(json.dumps(dict(**inputs(), binary=digest(CACHE/'mobile-core'))))

if __name__=='__main__':
    build()
