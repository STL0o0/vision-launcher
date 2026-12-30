"""Writes every mod's Cargo.toml and horizon-mod.toml from tools/mods.toml."""
import json, pathlib, tomllib

ROOT = pathlib.Path(__file__).resolve().parent.parent
SDK = "0ee5716f88bfaa425dfff7755b64244b5e99f17d"
VERSION = "0.1.0"
q = lambda text: json.dumps(text, ensure_ascii=False)

for id, mod in tomllib.loads((ROOT / "tools/mods.toml").read_text("utf-8")).items():
    folder = ROOT / "mods" / id
    (folder / "src").mkdir(parents=True, exist_ok=True)
    license = mod.get("license", "GPL-3.0-only")
    (folder / "Cargo.toml").write_text(f'''[package]
name = "{id}"
version = "{VERSION}"
edition = "2024"
license = "{license}"
publish = false
description = {q(mod["text"])}

[dependencies]
horizon-mod-api = {{ path = "../../../../../vision-sdk/crates/horizon-mod-api" }}
vision-config = {{ path = "../../kit" }}

[package.metadata.horizon]
sdk = "{SDK}"

[workspace]
''', "utf-8", newline="\n")
    manifest = folder / "horizon-mod.toml"
    old = manifest.read_text("utf-8") if manifest.exists() else ""
    wasm = old[old.index("[wasm]"):] if "[wasm]" in old else ""
    credit = "A port of " + mod["from"] if mod["from"] else mod.get("after", "")
    credits = f"credits = {q(credit)}\n" if credit else ""
    manifest.write_text(f'''id = "{id}"
name = {q(mod["name"])}
version = "{VERSION}"
description = {q(mod["text"])}
authors = ["STL0o0"]
{credits}license = "{license}"
api = "0.2"
side = "client"
capabilities = ["registries"]
''' + (f"\n{wasm}" if wasm else ""), "utf-8", newline="\n")
    print(id)
