"""Puts the built mods into a modpack: pack.py FOLDER_OF_HMODS OUT

Writes vision-mods.hpack for launchers that know packs, and Vision-Mods.zip to unpack into a game
folder by hand. The mods that change how the game looks or plays at once start turned off."""
import hashlib, pathlib, sys, tomllib, zipfile

ROOT = pathlib.Path(__file__).resolve().parent.parent
GAME, VERSION = "26.4.1", "0.1.0"
OFF = """time_changer weather_changer trails hitboxes nick_hider auto_text black_bar
inventory_snow watermark color_saturation hand_view""".split()
README = f"""Vision Mods {VERSION}, for Horizon and Minecraft {GAME}

1. Close the game.
2. Copy the folder "horizon-mods" and the file "horizon-mods.txt" into Horizon's game folder.
   If you already have a horizon-mods.txt, add the lines of this one to yours instead.
3. Start Horizon. The first start takes about a minute longer. Each mod's settings are in its Mods menu.
   To turn a mod on or off, write true or false behind its name in horizon-mods.txt while the game is closed, or use
   Horizon's launcher.

Off at first: {", ".join(OFF).replace("_", " ")}.
Full Bright, Toggle Sprint and Hotbar Scrolling are loaded, but do nothing until you turn on their switches in the
Mods menu.
Some servers do not allow every mod. Look at their rules first.

Source, licences and the projects these were ported from:
https://github.com/STL0o0/vision-launcher/tree/mods
Not affiliated with Mojang or Microsoft.
"""

built, out = map(pathlib.Path, sys.argv[1:3])
out.mkdir(parents=True, exist_ok=True)
ids = list(tomllib.loads((ROOT / "tools/mods.toml").read_text("utf-8")))
files = {id: (built / f"{id}.hmod").read_bytes() for id in ids}
on = {id: str(id.removeprefix("vision_") not in OFF).lower() for id in ids}
assert len([x for x in on.values() if x == "false"]) == len(OFF), "a name in OFF is no mod"


def write(name, entries):
    with zipfile.ZipFile(out / name, "w", zipfile.ZIP_DEFLATED) as pack:
        for path, data in entries.items():
            # A fixed date: the same mods make the same file
            pack.writestr(zipfile.ZipInfo(path, (2026, 1, 1, 0, 0, 0)), data, zipfile.ZIP_DEFLATED)


manifest = f'''format = 1
id = "vision_mods"
name = "Vision Mods"
version = "{VERSION}"
description = "Zoom, HUDs, crosshairs, better chat and more: the parts of Vision that work without it."
authors = ["STL0o0"]
game = "{GAME}"
''' + "".join(f'''
[[mods]]
id = "{id}"
version = "{VERSION}"
sha256 = "{hashlib.sha256(data).hexdigest()}"
on = {on[id]}
''' for id, data in files.items())
tomllib.loads(manifest)
write("vision-mods.hpack", {"horizon-modpack.toml": manifest})
write("Vision-Mods.zip", {
    "README.txt": README.replace("\n", "\r\n"),
    "horizon-mods.txt": "".join(f"mod.{id}:{on[id]}\n" for id in ids),
    **{f"horizon-mods/{id}.hmod": data for id, data in files.items()},
})
print(len(ids), "mods")
