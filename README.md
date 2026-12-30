# Vision mods

Parts of [Vision](https://github.com/STL0o0/vision-launcher) as separate mods for
[Horizon](https://github.com/horizon-rust/horizon). They work without Vision.

`tools/mods.toml` lists them with the project each one is ported from; `tools/make.py` writes their
manifests from it and `tools/icons.py` draws their icons. A mod is built with
`cargo horizon-mod build --wasm` in its folder, with Horizon's source as `vision-sdk` five folders up.

GPL-3.0-only (`LICENSE`), except the mods whose manifest says AGPL-3.0-or-later
(<https://www.gnu.org/licenses/agpl-3.0.html>).
Not affiliated with Mojang or Microsoft.
