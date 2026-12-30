"""Create a network-free side-by-side browser for local q04 colour frames."""

import json
import re
import sys
import tomllib
from hashlib import sha256
from pathlib import Path

from scope import labs


def data(root):
    tasks = tomllib.loads(Path("specs/planning/tasks.toml").read_text("utf8"))
    labels = {
        row["experiments"][0]: row["title"]
        for row in tasks["task"]
        if row["kind"] == "experiment"
    }
    result = {}
    for key in labs:
        path = root / key
        manifest = (path / "manifest.json").read_bytes()
        index = json.loads((path / "index.json").read_bytes())
        if index["manifest"] != sha256(manifest).hexdigest():
            raise ValueError(f"{key} unsealed manifest")
        d = json.loads(manifest)
        if d["id"] != key or d["revision"] != root.name or d["source"] != "host":
            raise ValueError(f"{key} version mismatch")
        pairs = {}
        for f in d["frames"]:
            name = f["file"]
            if (
                not re.fullmatch(r"[a-z0-9_-]+-[LR]\.png", name)
                or name != f"{f['stage']}-{f['eye']}.png"
                or not (path / name).is_file()
                or name not in index["frames"]
            ):
                raise ValueError(f"{key} invalid file")
            group = pairs.setdefault(f["stage"], {})
            if f["eye"] in group:
                raise ValueError(f"{key} duplicate eye")
            group[f["eye"]] = {
                k: f[k]
                for k in (
                    "file",
                    "tick",
                    "run",
                    "action",
                    "readings",
                    "params",
                    "preview",
                )
            }
        review = Path("progress/quality/q04/review") / f"{root.name[:7]}-{key}.md"
        result[key] = {
            "title": labels[key],
            "pairs": pairs,
            "review": review.read_text("utf8") if review.exists() else "",
        }
    return result


PAGE = """<!doctype html><html lang="zh-CN"><meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; img-src 'self' file:">
<title>Physics · 逐帧复查</title>
<style>
*{box-sizing:border-box}body{background:#07141e;color:#eef6fa;margin:0;font:16px/1.6 system-ui}
main{max-width:1800px;margin:auto;padding:20px}header{display:flex;flex-wrap:wrap;align-items:center;gap:12px}
h1{font-size:22px;margin:0 12px 0 0;color:#83ebd6}select,button,input{font:inherit;border:1px solid #406074;background:#102739;color:inherit;padding:5px 10px;border-radius:6px;max-width:100%}
button{cursor:pointer}button:focus,button:hover{border-color:#83ebd6}small,figcaption{color:#a1bbca}
#eyes{display:flex;gap:12px;flex-wrap:wrap}figure{margin:0;flex:1 1 400px;max-width:100%}
img{display:block;width:100%;height:auto;max-height:72vh;object-fit:contain;object-position:left top}
pre{font:inherit;white-space:pre-wrap;overflow-wrap:anywhere}table{border-collapse:collapse}
td{padding:4px 20px 4px 0;border-bottom:1px solid #244256}td:nth-child(2){font-variant-numeric:tabular-nums;color:#83ebd6}
#details{display:flex;gap:36px;flex-wrap:wrap}section{flex:1 1 300px;min-width:0}summary{cursor:pointer;color:#feca79}
</style>
<main><header><h1>Physics · 逐帧复查</h1><input id="query" placeholder="编号或题名" aria-label="搜索实验">
<select id="lab" aria-label="实验"></select><button id="prev">上一帧</button>
<select id="stage" aria-label="动作"></select><button id="next">下一帧</button></header>
<small>主机模拟双眼 · REVISION · 点击任一眼查看原图。左右方向键切换动作。此页不签发评审。</small>
<p id="time"></p><div id="eyes"></div>
<div id="details"><section><h2>模拟读数</h2><table id="readings"></table></section>
<section><h2>原始记录</h2><details open><summary>独立评审</summary><pre id="doc"></pre></details></section></div></main>
<script>
const data=DATASET, el=id=>document.getElementById(id);
const select=el('lab'), stage=el('stage');
function show(){
 const item=data[select.value], pair=item?.pairs[stage.value],f=pair?.L;
 el('eyes').replaceChildren();el('readings').replaceChildren();
 el('doc').textContent=item?.review||'尚无记录';
 el('time').textContent=f?((f.preview?'预览 · ':'')+f.action+'  /  run '+f.run+'  /  tick '+f.tick):'无匹配题目';
 if(!f)return;
 for(const [side,v] of Object.entries(pair)){
  const box=document.createElement('figure'),cap=document.createElement('figcaption');
  cap.textContent=(side==='L'?'左眼':'右眼')+' · '+v.file;
  const a=document.createElement('a'),img=document.createElement('img');
  img.alt=cap.textContent;img.src=a.href=select.value+'/'+v.file;a.target='_blank';a.rel='noopener';
  a.append(img);box.append(cap,a);el('eyes').append(box);
 }
 for(const values of f.readings){
  const row=el('readings').insertRow();
  for(const v of values)row.insertCell().textContent=v;
 }
}
function choose(){stage.replaceChildren(...Object.keys(data[select.value]?.pairs||{}).map((s,i)=>new Option((i+1)+' · '+s,s)));show()}
function filter(){
 const q=el('query').value.toLowerCase();
 select.replaceChildren(...Object.entries(data).filter(([id,v])=>(id+v.title).toLowerCase().includes(q)).map(([id,v])=>new Option(id+' · '+v.title,id)));choose()
}
function step(n){if(stage.length){stage.selectedIndex=(stage.selectedIndex+n+stage.length)%stage.length;show()}}
el('query').oninput=filter;select.onchange=choose;stage.onchange=show;
el('prev').onclick=()=>step(-1);el('next').onclick=()=>step(1);
document.onkeydown=e=>{if(e.target.tagName==='INPUT'||e.target.tagName==='SELECT')return;if(e.key==='ArrowLeft')step(-1);if(e.key==='ArrowRight')step(1)};
filter();
</script></html>"""


if __name__ == "__main__":
    revision = sys.argv[1]
    if not re.fullmatch("[a-f0-9]{40}", revision):
        raise ValueError("use a full SHA")
    root = Path("dist/quality/q04") / revision
    cases = data(root)
    serial = json.dumps(cases, ensure_ascii=False, allow_nan=False).replace(
        "<", r"\u003c"
    )
    html = PAGE.replace("REVISION", revision[:7]).replace("DATASET", serial)
    (root / "viewer.html").write_text(html, "utf8")
    print(
        len(cases),
        "experiments,",
        sum(len(v["pairs"]) for v in cases.values()),
        "states",
    )
