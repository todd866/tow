#!/bin/bash
# Builds the game into one page, www/tow.html, that opens with a double click.
set -euo pipefail
cd "$(dirname "$0")"
cargo build --release --package tow-web --target wasm32-unknown-unknown
python3 - <<'P'
import base64, json, re
wasm = open("target/wasm32-unknown-unknown/release/tow_web.wasm", "rb").read()
src = open("core/src/level.rs").read()
levels = list(zip(re.findall(r'name: "(.*?)"', src), re.findall(r'hint: "(.*?)"', src)))
page = open("web/page.html").read()
page = page.replace("@WASM@", base64.b64encode(wasm).decode()).replace("@LEVELS@", json.dumps(levels))
open("www/tow.html", "w").write(page)
print(f"www/tow.html, {len(page) // 1024} KB")
P
