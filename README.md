# Vision mods

Parts of [Vision](https://github.com/STL0o0/vision-launcher) as separate mods for
[Horizon](https://github.com/horizon-rust/horizon). They work without Vision.

`tools/mods.toml` lists them with the project each one is ported from; `tools/make.py` writes their
manifests from it, `tools/icons.py` draws their icons and `tools/registry.py` writes their entries for
Horizon's mod list. A mod is built with
`cargo horizon-mod build --wasm` in its folder, with Horizon's source as `vision-sdk` five folders up.

For the modpack, `tools/packer-leaf.patch` goes on Horizon's source first and `HORIZON_MOD_LEAF=1` is
set: a mod then leaves out what it doesn't use. Without it 33 mods are more than Horizon's cache for
translated mods (1 GiB) holds, and it would translate them all at every start.

GPL-3.0-only (`LICENSE`), except the mods whose manifest says AGPL-3.0-or-later
(<https://www.gnu.org/licenses/agpl-3.0.html>).
Not affiliated with Mojang or Microsoft.
