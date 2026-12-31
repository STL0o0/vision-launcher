# Ports of Polyfrost's mods

Vision carries the features of Polyfrost's own client mods in its source. Each is finished, tested
and committed before the next starts. The originals were read at the revisions of 2026-12-28.

## Licences

| Original's licence | What Vision does |
| --- | --- |
| GPL-3.0, LGPL-3.0 | Ported. The built game is GPL-3.0 as a whole from the first port on. |
| LGPL-3.0 with OneConfig's additional terms | Ported and conveyed under the GPL, which their section 5 allows without the notice of section 3. No "OneConfig" or "Polyfrost" name or logo in the interface (section 1). |
| AGPL-3.0 | Ported into a module that keeps the AGPL notice (section 13 of the GPL allows the combination). |
| CC BY-NC-SA 4.0, PolyForm Shield | Not compatible: the code isn't read or copied. The features are written from the README. |

Credit for each original is in `THIRD_PARTY_NOTICES.md`.

## Not ported

- Voice chat (PolyPlus), by request.
- What needs Polyfrost's servers and accounts: PolyPlus' store, cosmetics, friends and hosted worlds.
  The engine's own friends, emotes and LAN play stay.
- Fixes for Minecraft 1.8.9 or for Java that have nothing to fix here: Legacy-Starlight,
  ForgeCompat, the Forge and Mixin parts of PolyPatcher, CrashPatch's mixin reports.
- Forks of other people's mods, libraries, build tools, servers and websites.

## Order and state

States: `todo`, `doing`, `done` (built, tested, committed).

| # | Original | Licence | In Vision | State |
| --- | --- | --- | --- | --- |
| 0 | Vision's base: menus, speed, opening animation | | | doing |
| 1 | OneConfig: config tree, option kinds, files | LGPL+ | settings model | done |
| 2 | OneConfig: settings screen, mod cards, search | LGPL+ | Right Shift menu | done |
| 3 | OneConfig: HUD editor | LGPL+ | HUD editor | done |
| 4 | OneConfig: keybinds page | LGPL+ | Keybinds | done |
| 5 | OneConfig: profiles, themes, notifications | LGPL+ | Profiles, Themes | done |
| 6 | OneClient: main menu, bundle and mod screen | GPL | main menu, Mods | done |
| 6b | PolyPlus: the lobby (main menu with the player in a scene), switchable with Vision's own menu | GPL | Main menu style | done |
| 6c | PolyPlus, OneConfig: first-launch setup and a tour on every menu, replayable | GPL, LGPL+ | Tours | done |
| 6d | PolyPlus: chat emoji and their picker, the watermark, the time the game took to load, the window's title, the sensitivity converter | GPL | Chat Emoji, Watermark, Settings | done |
| 7 | EvergreenHUD: every HUD widget | GPL | HUD elements | done |
| 7b | EvergreenHUD's media card and lyrics, PolyPlus's pause-screen player | GPL | Now Playing (Spotify and any other player, through the system's media controls) and Lyrics | done |
| 8 | VanillaHUD | GPL | HUD elements | done |
| 9 | PolySprint | AGPL | Toggle Sprint | done |
| 10 | PolyCrosshair (with CrosshairV2) | GPL | Crosshair | done |
| 11 | PolyHitbox | GPL | Hitboxes | done |
| 12 | PolyNametag | GPL | Name Tags | done |
| 13 | TeamColors | GPL | Team Colors | done |
| 14 | DamageTint | LGPL | Damage Tint | done |
| 15 | GlintColorizer | GPL | Enchantment Glint | done |
| 16 | ColorSaturation | GPL | Color Saturation | done |
| 17 | PolyBlur | GPL | Motion Blur | done |
| 18 | PolyTime | GPL | Time Changer | done |
| 19 | PolyWeather | GPL | Weather Changer | done |
| 20 | PolyFullBright | GPL | Full Bright | done |
| 21 | PolyZoom (with PolyZoomOld) | GPL | Zoom | done |
| 22 | BehindYouV3, FOVTweaks | GPL | Camera Views, FOV Changer | done |
| 23 | OverflowAnimationsV2 | GPL | Old Animations | done |
| 24 | OverflowParticles | GPL | Particles | done |
| 25 | SoundTweaks | GPL | Sound Volumes | done |
| 26 | Chatting | GPL | Better Chat | done |
| 27 | ChatTweaks | CC-NC: from the README | Chat Tweaks | done |
| 28 | AutoText | AGPL | Auto Text | done |
| 29 | REDACTION | GPL | Black Bar, Inventory Snow, Hand View | done |
| 30 | BlockOverlay | GPL | Block Overlay | done |
| 31 | NickHider | GPL | Nick Hider | done |
| 32 | Small tweaks: RenderTweaks, DroppedItemTweaks, ShakeTweaks, MountOpacity, ScrollTweaks, BetterScreens, NumericalEnchantments, FPSLimiter, LegacyTweaks, Easeify, Spice | GPL, LGPL | Render Tweaks, Dropped Items, Steady View, Mount Opacity, Hotbar Scrolling, Better Screens, Numerical Enchantments, FPS Limiter, Overlays | done |
| 33 | ConfirmDisconnect, OverlayTweaks, WindowedFullscreen, PolyPatcher's client tweaks | CC-NC: from the README | Entity Limits, Overlays, Render Tweaks, Ask before leaving (borderless full screen was there) | done |
| 34 | LegacySkinLayers, LegacyWaveyCapes | GPL | 3D Skins, Wavy Capes | done |
| 35 | CrashPatch | GPL | Crash Screen | done |
| 36 | Hytils-Reborn | GPL | Hypixel | done |
| 37 | PolyDebug | GPL | Slow Mod Finder | done |
| 38 | PolyReflex | GPL | Low Latency | done |
| 39 | Polydium | PolyForm Shield: from the README | Polydium | done |
| 40 | SmartSearch | GPL | Smart Search | done |
| 41 | Keyframe | AGPL | Replay | done |
| 42 | Vision's own: capes from laby.net and SkinMC, skins, the skin editor (no code of another's) | | Wardrobe | done |
| 43 | Vision's own (no code of another's): the camp lobby, Horse Info, Crystal Optimizer | | Main menu, Horse Info, Crystal Optimizer | done |
| 44 | AppleSkin, Shield Fixes, ExploitPreventer and OpSec, ConfirmDisconnect: from what their pages say they do | | Apple Skin, Shield Fixes, Exploit Preventer, Confirm Disconnect | done |
