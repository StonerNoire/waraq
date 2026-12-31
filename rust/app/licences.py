"""Prints the licences of everything inside the app for one platform: fonts, icons and Rust libraries."""
import json, pathlib, subprocess, sys
root = pathlib.Path(__file__).resolve().parents[1]
meta = json.loads(subprocess.run(["cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", sys.argv[1]], cwd=root, capture_output=True, check=True, text=True).stdout)
print("Waraq. Copyright © 2026 StonerNoire\n\nWaraq is free software: you can redistribute it and/or modify it under the terms of the GNU General Public License as published by the Free Software Foundation, either version 3 of the License, or (at your option) any later version. It comes without any warranty. The source code is at https://github.com/StonerNoire/waraq\n\n" + (root / "../LICENSE").read_text().rstrip() + "\n\n" + "=" * 70)
print("Waraq includes the work of others. Their licences follow.\n")
for f in sorted([*(root / "../Resources/Fonts").glob("*.txt"), *(root / "app/fonts").glob("*.txt")]): print("=" * 70 + f"\nFont: {f.stem}\n\n" + f.read_text(errors="replace").strip() + "\n")
print("=" * 70 + "\nIcons: Lucide (lucide.dev)\n\n" + (root / "app/lucide.txt").read_text().strip() + "\n")
seen = {}
for p in sorted(meta["packages"], key=lambda p: p["name"]):
    if p["source"] is None: continue
    d = pathlib.Path(p["manifest_path"]).parent; files = [f for f in sorted(d.iterdir()) if f.is_file() and f.name.upper().startswith(("LICEN", "COPYING", "NOTICE", "UNLICENSE"))]
    print("=" * 70 + f"\n{p['name']} {p['version']}: {p.get('license') or 'see below'}\n{p.get('repository') or ''}\n")
    for f in files:
        t = f.read_text(errors="replace").strip()
        if t in seen: print(f"{f.name}: the same text as in {seen[t]}\n")
        else: seen[t] = f"{p['name']} {f.name}"; print(f"{f.name}\n\n{t}\n")
