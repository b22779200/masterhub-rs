#!/usr/bin/env python3
"""把 src/ 組成可單獨開啟的 masterhub-prototype.html（圖片與授權聲明都內嵌）。只用標準庫。"""
import base64
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parent
SRC = ROOT / "src"


def text(path):
    return path.read_text(encoding="utf-8")


images = {
    p.stem: "data:image/webp;base64," + base64.b64encode(p.read_bytes()).decode()
    for p in sorted((SRC / "device").glob("*.webp"))
}
notice = "\n\n".join(text(p) for p in sorted((ROOT / "licenses").glob("*.txt"))).replace("--", "- -")
script = "\n".join(
    [f"const DEVICE = {json.dumps(images)};", text(SRC / "icons.js"), text(SRC / "data.js"), text(SRC / "app.js")]
)
html = text(SRC / "index.html")
html = html.replace("/*CSS*/", text(SRC / "app.css")).replace("/*JS*/", script).replace("<!--NOTICE-->", f"<!--\n{notice}\n-->")
out = ROOT / "masterhub-prototype.html"
out.write_text(html, encoding="utf-8", newline="\n")
print(f"{out.name}: {out.stat().st_size // 1024} KB")
