"""Writes the entries for Horizon's mod list: registry.py FOLDER_OF_HMODS LIST_CHECKOUT DATE

One page and one icon for each mod, made from tools/mods.toml, into a checkout of
github.com/horizon-rust/horizon-mods."""
import hashlib, json, pathlib, shutil, sys, tomllib

ROOT = pathlib.Path(__file__).resolve().parent.parent
GAME, VERSION = "26.4.1", "0.1.0"
q = lambda text: json.dumps(text, ensure_ascii=False)

built, listing, date = pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2]), sys.argv[3]
for id, mod in tomllib.loads((ROOT / "tools/mods.toml").read_text("utf-8")).items():
    source = f"https://github.com/STL0o0/vision-launcher/tree/mods/mods/{id}"
    links = " and ".join(f"[{r.split('/')[1]}](https://github.com/{r})" for r in mod["repos"])
    credit = f"A port of {mod['from']}" if mod["from"] else mod.get("after", "Written for Vision")
    text = f"""{mod['about']}

Its settings are in the game's Mods menu.

**Multiplayer:** some servers don't allow every client mod, and an anticheat may flag some features. Check the server's rules first.

{credit}.{f' The original: {links}. Its authors do not make or endorse this version.' if links else ''}

One of the separate mods of [Vision](https://github.com/STL0o0/vision-launcher). It works without Vision. Made with the help of Claude. Not affiliated with Mojang or Microsoft.
"""
    assert len(mod["text"]) <= 160 and '"""' not in text and "\\" not in text, id
    data = (built / f"{id}.hmod").read_bytes()
    (listing / f"mods/{id}.toml").write_text(f'''id = "{id}"
kind = "mod"
name = {q(mod["name"])}
summary = {q(mod["text"])}
description = """
{text}"""
authors = ["STL0o0"]
owners = ["STL0o0"]
owner_ids = [165874179]
license = "{mod.get("license", "GPL-3.0-only")}"
source = "{source}"
icon = "icons/{id}.png"
categories = ["utility"]
tags = {json.dumps(mod["tags"])}

[[versions]]
version = "{VERSION}"
published = "{date}"
game = "{GAME}"
file = "{id}-{VERSION}.hmod"
sha256 = "{hashlib.sha256(data).hexdigest()}"
changelog = "First release."
''', "utf-8", newline="\n")
    shutil.copy(ROOT / f"mods/{id}/icon.png", listing / f"icons/{id}.png")
    print(id)
