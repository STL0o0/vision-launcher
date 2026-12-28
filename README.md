# Vision

A Minecraft launcher in Rust, with an [Iced](https://iced.rs) interface. It plays Minecraft on
[Horizon](https://github.com/horizon-rust/horizon), the open source Rust engine. Java support comes next.

## Run

```sh
cargo run -p vision_app
```

Sign in with a Microsoft account that owns Minecraft, then press Play. The first launch downloads the game and
Horizon and prepares them.

Vision keeps its files in `%APPDATA%\Vision\Launcher` (`Launcher-dev` for debug builds). Set `VISION_DATA_DIR` to
use another folder.

## Layout

| Crate | What it does |
| --- | --- |
| `vision_app` | The interface: `home.rs`, `settings_view.rs`, shared widgets in `ui.rs` |
| `vision_engine` | Settings, launching, Horizon, storage |
| `vision_auth`, `vision_java`, `vision_mc`, `vision_net`, `vision_events`, `vision_common`, `polyio` | From OneLauncher: sign-in, Java runtimes, game files, downloads, events, paths |

## Test

```sh
cargo test --workspace
```

Set `VISION_SHOTS` to an absolute folder to save a PNG of every screen. The full download is tested with
`VISION_DATA_DIR=<folder> cargo test -p vision_engine -- --ignored`.

## Before sharing a build

Set `VISION_MICROSOFT_CLIENT_ID` to your own Azure app, approved by Mojang for the Minecraft API. Local builds fall back
to OneClient's.

## License

GPL-3.0-only. Parts come from Polyfrost's [OneLauncher](https://github.com/Polyfrost/OneLauncher); see
[ATTRIBUTION.md](ATTRIBUTION.md). Not made or endorsed by Polyfrost, the Horizon Team, Mojang or Microsoft.
