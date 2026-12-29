"""Standalone, offline gallery of screenshots read from the built UI test."""
import base64
import json
from pathlib import Path

dist = Path(__file__).resolve().parents[1] / 'dist'
version = json.loads((dist.parent / 'package.json').read_text())['version']
groups = [
    ('编辑网络', 'editor'), ('网络服务', 'services'), ('省电策略','power'),
    ('我的网络','networks'), ('节点与监听','nodes'), ('协议与打洞','punch'),
    ('传输与纠错','fec'), ('网卡与性能','nic'), ('子网与路由','routes'),
    ('代理与转发','forward'), ('中转策略','relay'), ('Magic DNS','dns'),
    ('访问控制','acl'), ('ACL 规则','rule'), ('WireGuard','portal'),
    ('出口节点','exit'), ('深色模式','width430'), ('窄屏','width320')
]
sections = []
for title, name in groups:
    data = base64.b64encode((dist / 'previews' / (name + '.png')).read_bytes()).decode()
    sections.append(f'<button><span>{title}</span><img src="data:image/png;base64,{data}" alt="{title}"></button>')
html = """<!doctype html>
<html lang="zh-CN"><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<title>EasyTier Magisk Module """ + version + """ · 界面预览</title>
<style>
*{box-sizing:border-box}body{margin:0;padding:clamp(15px,4vw,60px);font:16px system-ui,sans-serif;color:#192239;background:#f5f6fc}
main,header{max-width:1350px;margin:auto}header{margin-bottom:24px;display:flex;gap:10px;flex-wrap:wrap;justify-content:space-between;align-items:center}h1{font-size:24px;margin:0}i{color:#4b53d7;font-style:normal}small{color:#59657c}
main{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(285px,100%),1fr));gap:24px}
button{font:inherit;font-weight:600;display:block;padding:12px;border:1px solid #e4e7f1;background:white;color:inherit;border-radius:22px;text-align:left;align-self:start;cursor:zoom-in}
button:hover{border-color:#555fdc}span{display:block;margin:2px 8px 12px}img{display:block;width:100%;border-radius:14px}
dialog{border:0;background:white;border-radius:20px;padding:8px;max-width:96vw}dialog img{max-height:90vh;object-fit:contain;width:auto;max-width:91vw;cursor:zoom-out}dialog::backdrop{background:#0b153abb}
</style><header><h1>EasyTier <i>Magisk Module</i>　""" + version + """</h1><small>WebUI · 模拟配置 · 点击图片放大，可用方向键切换</small></header><main>""" + ''.join(sections) + """</main>
<dialog><img alt="预览"></dialog>
<script>
const list=[...document.querySelectorAll('main img')],d=document.querySelector('dialog');let cur=0;
function show(i){cur=(i+list.length)%list.length;d.querySelector('img').src=list[cur].src;if(!d.open)d.showModal()}
list.forEach((im,i)=>im.parentElement.onclick=()=>show(i));d.onclick=()=>d.close();
document.onkeydown=e=>{if(d.open&&['ArrowLeft','ArrowRight'].includes(e.key))show(cur+(e.key==='ArrowLeft'?-1:1))}
</script></html>"""
(dist / f'EasyTier-Magisk-Module-{version}-preview.html').write_text(html)
