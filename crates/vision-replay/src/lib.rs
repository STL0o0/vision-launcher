//! Vision's Replay: a rewrite of Polyfrost's Keyframe (AGPL-3.0, see `THIRD_PARTY_NOTICES.md`).
//! It records what the client is told and does, keeps the last seconds at hand, and turns
//! recordings into videos. The game (`crates/horizon-client/src/game/interface/vision_replay.rs`)
//! hands over what happens and plays what it is given.
#![forbid(unsafe_code)]
pub mod camera;
pub mod desk;
pub mod export;
pub mod ffmpeg;
pub mod file;
pub mod fly;
pub mod highlights;
pub mod hud;
pub mod job;
pub mod layout;
pub mod library;
pub mod mirror;
pub mod record;
pub mod reel;
pub mod settings;
pub mod tape;
pub mod timeline;
pub mod view;
