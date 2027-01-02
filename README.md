# Vision

A free Minecraft launcher and game client in one, written in Rust. Your worlds hang on a rope as photos,
the main menu is a camp by the fire, and more than 50 mods are built in, each with a switch.

**[Join the Vision Discord](https://discord.gg/EZ3xMxs5aM)** · [Website](https://stl0o0.github.io/vision/) · [Download](https://github.com/STL0o0/vision-launcher/releases/latest)

![The Vision launcher, with worlds hanging on a rope at sunset](site/img/launcher.webp)

Vision runs on Windows 10 and 11, and on Linux from 2022 on (both 64-bit). You need a Microsoft account that owns
Minecraft: Java Edition. The game part is built on [Horizon](https://github.com/horizon-rust/horizon), the open source
Rust engine; its source with Vision's changes is the branch
[`engine`](https://github.com/STL0o0/vision-launcher/tree/engine).

Something doesn't work? Open the Console in the launcher, press Copy, and ask on Discord. Your tokens are never in it.

Whose work Vision builds on is in [ATTRIBUTION.md](ATTRIBUTION.md). Vision is free software under the GPL-3.0. It is not
an official Minecraft product, and not approved by or associated with Mojang or Microsoft.

## Run

```sh
cargo run -p vision_app
```

Sign in with a Microsoft account that owns Minecraft, then press Play. The first launch downloads the game and
Horizon and prepares them.

Vision keeps its files in `%APPDATA%\Vision\Launcher`, on Linux in `~/.local/share/Vision/Launcher` (`Launcher-dev` for debug builds). Set `VISION_DATA_DIR` to
use another folder.

## Layout

| Crate | What it does |
| --- | --- |
| `vision_app` | The interface: the frame in `chrome.rs`, `home.rs`, `pages.rs`, `settings_view.rs`, `setup.rs`, `console.rs`, shared widgets in `ui.rs`. The artwork in `assets/art` was taken in the game |
| `vision_engine` | Settings, launching, running games, logs, Horizon, worlds, storage |
| `vision_auth`, `vision_java`, `vision_mc`, `vision_net`, `vision_events`, `vision_common`, `polyio` | From OneLauncher: sign-in, Java runtimes, game files, downloads, events, paths |

## Test

```sh
cargo test --workspace
```

Set `VISION_SHOTS` to an absolute folder to save a PNG of every screen. The full download is tested with
`VISION_DATA_DIR=<folder> cargo test -p vision_engine -- --ignored`.

## Updates

The launcher looks at this repository's latest release when it opens (Settings, "Update by itself") and installs a newer
launcher and engine from it, checked against the checksums GitHub lists. To make one, raise the version in `Cargo.toml` and run

```powershell
tools\release.ps1 -Publish
```

It makes `Vision-Setup.exe` with [Inno Setup](https://jrsoftware.org/isinfo.php), which is what people download, and the two
files that installed launchers update from. It leaves out everything that was made from your own copy of Minecraft. The engine's source is this repository's `engine`
branch: Horizon with Vision's changes on top. It needs a 64-bit Windows or Linux and a processor from about 2013 or newer (AVX2).

### Linux

`tools/release-linux.sh LAUNCHER_SOURCE ENGINE_SOURCE vision-engine-windows-x64.zip OUT` makes the same for Linux. Run it on
Ubuntu 22.04, so that the programs start on every newer system. `Vision-Linux.tar.gz` is for people: unpack it and run
`./install.sh`, which needs no root (`./install.sh --uninstall` removes it). `release.ps1 -Publish -Linux OUT` adds the
files to the release.

## Website

`site` is <https://stl0o0.github.io/vision/>. `tools\publish-site.ps1` puts changes online. The landscape on it is
`world.js`, plain WebGL without a library; its block textures are painted in code and are not Minecraft's files.

## Before sharing a build

Vision signs in with its own Azure app, which Mojang has to approve for the Minecraft API
(<https://aka.ms/mce-reviewappid>). A fork sets its own with `VISION_MICROSOFT_CLIENT_ID`; the app needs the redirect
address `http://localhost` under "Mobile and desktop applications".

## License

GPL-3.0-only. Parts come from Polyfrost's [OneLauncher](https://github.com/Polyfrost/OneLauncher); see
[ATTRIBUTION.md](ATTRIBUTION.md). Not made or endorsed by Polyfrost, the Horizon Team, Mojang or Microsoft.
