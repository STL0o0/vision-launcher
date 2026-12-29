//! Where Vision's Chat Tweaks (`vision_mods::chat_tweaks`) reach the chat: what the engine's chat
//! does by itself is told to it (`horizon_client::chat::tweaks`), and here are saving it, the sound
//! for the player's name and what shows under the mouse.
use super::{Game, vision_hub::with};
use horizon_client::{
    chat::tweaks::Kept,
    hud::HudBatch,
    text::{self, ClickEvent, Style, Text},
};
use std::{
    path::PathBuf,
    sync::{Arc, mpsc::Receiver},
    time::Duration,
};
use vision_client::{
    mods::{
        chat_tweaks::{
            self as mods, CHAT_TWEAKS, ChatTweaks, Keep, When,
            history::{self, History},
            preview::{self, Source},
        },
        crash,
    },
    vision_hud::photo::{Photo, Ready},
    vision_net::Wire,
};

#[derive(Default)]
pub(in crate::game) struct VisionChatTweaks {
    history: History,
    /// The chat was cleared for another world or server, which is still to be looked at.
    moved: bool,
    /// Where what is said now is saved.
    file: Option<PathBuf>,
    /// The chat of the last visit, on its way.
    old: Option<Receiver<Vec<Kept>>>,
    /// The picture last pointed at.
    picture: Wire<Photo>,
    /// The line that was just sent leaves the chat open.
    pub(super) stay: bool,
}

impl Game<'_> {
    /// A frame begins.
    pub(in crate::game) fn vision_chat_tweaks_frame(&mut self) {
        let set = CHAT_TWEAKS.get();
        self.ui
            .chat
            .set_tweaks(&self.gui.atlas, set.engine().as_ref());
        if std::mem::take(&mut self.vision_chat_tweaks.moved) {
            self.vision_chat_arrives(&set);
        }
        self.vision_chat_save();
        if mods::wants_to_forget() {
            let folder = with(|v| v.folder());
            self.vision_chat_tweaks.history.forget(&folder);
            with(|v| v.tell("Chat Tweaks", "The saved chats are deleted."));
        }
        if let Some(old) = &self.vision_chat_tweaks.old
            && let Ok(old) = old.try_recv()
        {
            self.vision_chat_tweaks.old = None;
            self.vision_chat_restore(old, set.divider);
        }
        let heard = self.ui.chat.take_heard();
        if heard.is_empty() {
            return;
        }
        let Some(r) = &self.remote else { return };
        let Some(name) = r.players.get(&r.profile) else {
            return;
        };
        if heard.iter().any(|line| mods::is_named(line, name)) {
            let (event, pitch) = set.ping_sound.sound();
            self.audio.play_ui(event, pitch, set.ping_volume / 100.0);
        }
    }

    /// Saves what came since the last time.
    fn vision_chat_save(&mut self) {
        let new = self.ui.chat.take_kept();
        let state = &mut self.vision_chat_tweaks;
        if let Some(file) = &state.file
            && !new.is_empty()
        {
            state.history.add(file, new);
        }
    }

    fn vision_chat_restore(&mut self, old: Vec<Kept>, divider: bool) {
        let Some(last) = old.last() else { return };
        let day = chrono::DateTime::from_timestamp(last.at, 0).unwrap_or_default();
        let day = day.with_timezone(&chrono::Local).format("%-d %B %Y, %H:%M");
        let line = Text::literal(format!("\u{2500}\u{2500} {day} \u{2500}\u{2500}"));
        let line = divider.then(|| line.with_color(text::DARK_GRAY));
        self.ui.chat.restore(&self.gui.atlas, old, line);
    }

    /// The chat was cleared for another world or server.
    pub(super) fn vision_chat_moves(&mut self) {
        self.vision_chat_save();
        self.vision_chat_tweaks.moved = true;
        self.vision_chat_tweaks.old = None;
    }

    /// What was said here the last time comes back.
    fn vision_chat_arrives(&mut self, set: &ChatTweaks) {
        let place = crash::here();
        let file = match set.keep {
            _ if !set.enabled || self.replay.playing() => None,
            Keep::Off => None,
            Keep::One => Some(None),
            // Not of a world somebody else opened, which has no address of its own.
            Keep::Each => place.as_ref().map(Some),
        };
        let account = self.own_profile_name();
        let state = &mut self.vision_chat_tweaks;
        state.file = file.map(|place| {
            let folder = with(|v| v.folder());
            history::file(&folder, &account, place)
        });
        let history = &mut state.history;
        let most = set.size as usize;
        state.old = state.file.as_ref().map(|file| history.read(file, most));
    }

    /// `style` with what a click on it does and when its message came, for its tooltip.
    pub(super) fn vision_chat_tip(
        &self,
        mut style: Style,
        point: (f64, f64),
        height: i32,
    ) -> Style {
        let set = CHAT_TWEAKS.get();
        if !set.enabled || style.hover_item.is_some() || style.hover_entity.is_some() {
            return style;
        }
        let does = style.click.as_ref().filter(|_| set.says);
        let does = does.and_then(mods::does);
        let hovered = set.times == When::Hover;
        let time = hovered.then(|| {
            let (x, y) = point;
            self.ui.chat.time_at(height, x, y, set.format())
        });
        let more: Vec<Text> = [does, time.flatten()]
            .into_iter()
            .flatten()
            .map(|line| Text::literal(line).with_color(text::GRAY))
            .collect();
        for line in more {
            style.hover = Some(Arc::new(match style.hover.take() {
                Some(hover) => Text::clone(&hover).append(Text::literal("\n")).append(line),
                None => line,
            }));
        }
        style
    }

    /// The picture behind `click`, next to the mouse.
    pub(super) fn vision_chat_preview(&self, batch: &mut HudBatch, click: Option<&ClickEvent>) {
        let set = CHAT_TWEAKS.get();
        if !set.enabled || !set.pictures {
            return;
        }
        let Some(source) = click.and_then(|click| preview::source(click, set.web)) else {
            return;
        };
        let Some(photo) = self.vision_chat_photo(&source) else {
            return;
        };
        let (w, h) = (batch.width, batch.height);
        const EDGE: f32 = 6.0;
        let (room_w, room_h) = (w - 2.0 * EDGE, h - 2.0 * EDGE);
        let whole = self.has_shift_down();
        let part = if whole { 1.0 } else { set.picture_size / 100.0 };
        let room = (room_w * part, room_h * part);
        let size = (photo.width, photo.height);
        let (pw, ph) = preview::fitted(size, room, batch.scale);
        let mouse = self.cursor.pixel();
        // Above the tooltip that says what the click does, or below when there is no room.
        let above = mouse.1 - 24.0 - ph;
        let y = if above >= EDGE { above } else { mouse.1 + 14.0 };
        let y = y.clamp(EDGE, (h - EDGE - ph).max(EDGE));
        let x = (mouse.0 + 9.0).clamp(EDGE, (w - EDGE - pw).max(EDGE));
        let atlas = &self.gui.atlas;
        batch.fill(atlas, x - 1.0, y - 1.0, pw + 2.0, ph + 2.0, 0xFF10_1010);
        photo.draw(batch, [x, y, pw, ph], !0);
    }

    fn vision_chat_photo(&self, source: &Source) -> Option<Photo> {
        const LONG: Duration = Duration::from_secs(3600);
        const AGAIN: Duration = Duration::from_secs(10);
        let ready = Ready {
            most: 1920,
            ..Ready::default()
        };
        let asked = source.clone();
        let ask = move || Photo::load(&asked.bytes()?, ready);
        let picture = &self.vision_chat_tweaks.picture;
        picture.poll(source.name(), LONG, AGAIN, ask)
    }

    /// A line is sent: with Shift held it leaves the chat open.
    pub(super) fn vision_chat_sends(&mut self, shift: bool) {
        let set = CHAT_TWEAKS.get();
        self.vision_chat_tweaks.stay = set.enabled && set.stay && shift;
    }
}
