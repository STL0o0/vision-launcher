use super::*;
use crate::ui_theme::menu;

/// The title's buttons are one column in the middle, under the wordmark the opening animation
/// leaves there.
const MAIN_WIDTH: f32 = 172.0;
const ICONS_WIDTH: f32 = 68.0;
/// The button of the last server.
pub(super) const REJOIN_BUTTON: u8 = 9;
/// Between the wordmark's tagline and the first button.
const MAIN_GAP: f32 = 14.0;
/// The wordmark's top and height, and the column's left edge and first button's top, with `extra`
/// buttons added to it: together they are centred in the height.
fn main_layout(w: f32, h: f32, extra: f32) -> ([f32; 2], (f32, f32)) {
    let rows = 116.0 + extra * 24.0;
    // What `ui_theme::boot_wordmark_sizes` comes to here, where there is room for it.
    let letters = (w / 16.0).min(h * 96.0 / 700.0);
    let word = (letters * 1.975).min(h - 16.0 - rows - MAIN_GAP).max(0.0);
    let top = ((h - 12.0 - word - MAIN_GAP - rows) / 2.0).floor().max(4.0);
    let x = ((w - MAIN_WIDTH) / 2.0).floor();
    ([top, word], (x, (top + word + MAIN_GAP).floor()))
}
pub(super) fn main_column(w: f32, h: f32, extra: f32) -> (f32, f32) {
    main_layout(w, h, extra).1
}
impl Title {
    /// How far the opening animation has turned into the menu.
    pub(super) fn morph(&self) -> menu::Morph {
        // Minecraft's own menu is there at once.
        menu::Morph::new(self.opening.filter(|_| !self.plain))
    }
    /// Whether the menu is all there, for whoever takes it over from the loading screen.
    pub fn settled(&self) -> bool {
        !matches!(self.mode, Mode::Main) || self.morph().settled()
    }

    /// How much of the lobby shows while it comes out of the boot screen, and whether it takes the
    /// pointer yet.
    pub fn lobby_opens(&self) -> (f32, bool) {
        let morph = self.morph();
        let shown = if morph.settled() { 1.0 } else { morph.lobby().min(0.999) };
        (shown, morph.takes_clicks())
    }

    /// What is behind the main menu.
    pub(super) fn draw_main(&self, atlas: &HudAtlas, batch: &mut HudBatch) {
        if self.plain {
            return;
        }
        let clock = self.started.elapsed().as_secs_f32();
        menu::backdrop(atlas, batch, self.morph(), clock, self.lobby.is_some());
    }
    /// The wordmark over the buttons.
    pub(super) fn draw_main_word(&self, atlas: &HudAtlas, batch: &mut HudBatch, w: f32, h: f32) {
        if self.plain {
            draw_logo(atlas, batch, w);
            return;
        }
        if let Some(logo) = self.lobby {
            // The lobby has it from there.
            if !self.morph().settled() {
                menu::wordmark(atlas, batch, self.morph(), menu::Ends::Logo(logo));
            }
            return;
        }
        let extra = self.added_buttons().len() as f32;
        let (word, _) = main_layout(w, h, extra);
        menu::wordmark(atlas, batch, self.morph(), menu::Ends::Over(word));
    }
    /// The yellow words beside Minecraft's logo (`SplashRenderer`).
    pub(super) fn draw_splash(&self, atlas: &HudAtlas, batch: &mut HudBatch, w: f32, splash: &str) {
        let splash = crate::vision::lettered(Text::literal(splash), batch.scale);
        let tw = atlas.font.width_text(&splash);
        let start = batch.vertices.len();
        let left = -(tw / 2.0).floor();
        batch.text_styled(atlas, &splash, left, -8.0, rgba(255, 255, 0, 255), true);
        let beat = (self.started.elapsed().as_secs_f32() * std::f32::consts::TAU).sin().abs();
        let scale = (1.8 - beat * 0.1) * 100.0 / (tw + 32.0);
        let (sin, cos) = (-20.0f32).to_radians().sin_cos();
        for v in &mut batch.vertices[start..] {
            let [x, y] = v.pos;
            v.pos = [
                w / 2.0 + 123.0 + scale * (x * cos - y * sin),
                69.0 + scale * (x * sin + y * cos),
            ];
        }
    }
    /// Puts the main menu's buttons where Minecraft has them.
    fn as_minecraft(buttons: &mut [Button], w: f32, h: f32, added: &[u8]) {
        let middle = (w / 2.0).floor();
        let shift = added.len() as f32 * 24.0;
        let mut y = (h / 4.0).floor() + 48.0;
        if !added.is_empty() {
            // Higher on short screens, so that the last ones stay clear of the small print.
            y = y.min(h - 128.0 - shift);
        }
        for b in buttons {
            let row = added.iter().position(|id| *id == b.id);
            let (x, down, wide) = match (b.id, row) {
                (_, Some(row)) => (-100.0, 72.0 + row as f32 * 24.0, 200.0),
                (1, _) => (-100.0, 0.0, 200.0),
                (4, _) => (-100.0, 24.0, 200.0),
                (8, _) => (-100.0, 48.0, 200.0),
                (5..=7, _) => (-34.0 + f32::from(b.id - 5) * 24.0, 72.0 + shift, 20.0),
                (3, _) => (-100.0, 96.0 + shift, 98.0),
                (2, _) => (2.0, 96.0 + shift, 98.0),
                _ => continue,
            };
            (b.x, b.y, b.w) = (middle + x, y + down, wide);
        }
    }
    /// One of the main menu's buttons, `lit` while it is pointed at or focused.
    pub(super) fn draw_main_button(
        &self,
        atlas: &HudAtlas,
        batch: &mut HudBatch,
        (w, h): (f32, f32),
        b: &Button,
        lit: bool,
    ) {
        let rect = [b.x, b.y, b.w, 20.0];
        let (left, top) = main_column(w, h, self.added_buttons().len() as f32);
        let row = (b.y - top) / 24.0 + (b.x - left) / MAIN_WIDTH * 0.8;
        let open = self.morph().button(row);
        let from = batch.vertices.len();
        crate::vision::halo(batch, atlas, rect, if lit { 1.0 } else { open.glow });
        let main = crate::vision::is_primary(b.agent_id);
        let color = crate::vision::menu_button(batch, atlas, rect, main, (lit, b.enabled));
        if let Some((icon, size)) = b.icon {
            let middle = (b.x + b.w / 2.0, b.y + 10.0);
            if !crate::vision::menu_icon(batch, atlas, icon, middle, color) {
                batch.sprite_scaled(
                    atlas,
                    &format!("gui/sprites/{icon}"),
                    b.x + (b.w / 2.0).floor() - (size / 2.0).floor(),
                    b.y + 10.0 - (size / 2.0).floor(),
                    size,
                    size,
                    u32::MAX,
                );
            }
        } else {
            let width = HudBatch::text_width(atlas, &b.label);
            // A long one slides in its box, as every button's does.
            if width > b.w - 30.0 {
                b.draw_label(batch, atlas, color);
            } else {
                let px = batch.scale.max(1.0);
                let x = ((b.x + (b.w - width) / 2.0) * px).round() / px;
                batch.text(atlas, &b.label, x, b.y + 6.0, color, false);
            }
        }
        fade_vertices_since(batch, from, open.shown);
        menu::blocks(atlas, batch, rect, &open, u32::from(b.id));
    }

    pub(super) fn buttons(&self, w: f32, h: f32) -> Vec<Button> {
        let mut buttons = self.raw_buttons(w, h);
        if !self.removed_children.is_empty() {
            buttons.retain(|b| !self.is_child_removed(&self.child_id(b)));
        }
        buttons
    }

    pub(super) fn raw_buttons(&self, w: f32, h: f32) -> Vec<Button> {
        // The game rules draw and press their own.
        if self.rules.borrow().is_some() {
            return Vec::new();
        }
        let (w, h) = (w.ceil(), h.ceil());
        let b = |x: f32, y: f32, w: f32, label: &str, enabled: bool, id: u8| Button {
            x,
            y,
            w,
            label: label.into(),
            label_key: None,
            enabled,
            id,
            agent_id: None,
            icon: None,
            trailing: None,
            action: None,
        };
        match &self.mode {
            // The lobby has its own.
            Mode::Main if self.lobby.is_some() => Vec::new(),
            Mode::Main => {
                let added = self.added_buttons();
                let own: Vec<u8> = added.iter().map(|(id, _)| *id).collect();
                let extra = added.len() as f32;
                let (x, y) = main_column(w, h, extra);
                let shift = extra * 24.0;
                let half = MAIN_WIDTH / 2.0 - 2.0;
                let rejoin = self.rejoin.as_deref().filter(|_| self.allows_multiplayer);
                let mut buttons = vec![
                    b(
                        x,
                        y,
                        MAIN_WIDTH,
                        &lang::get_or("menu.singleplayer", "Singleplayer"),
                        true,
                        1,
                    )
                    .identified("singleplayer")
                    .key("menu.singleplayer"),
                    b(
                        x,
                        y + 24.0,
                        if rejoin.is_some() { half } else { MAIN_WIDTH },
                        &lang::get_or("menu.multiplayer", "Multiplayer"),
                        self.allows_multiplayer,
                        4,
                    )
                    .identified("multiplayer")
                    .key("menu.multiplayer"),
                    b(
                        x,
                        y + 48.0,
                        MAIN_WIDTH,
                        &lang::get_or("menu.online", "Minecraft Realms"),
                        // TitleScreen.createNormalMenuOptions: Realms is off when
                        // multiplayer is.
                        self.allows_multiplayer,
                        8,
                    )
                    .identified("minecraft-realms")
                    .key("menu.online"),
                ];
                if let Some(address) = rejoin {
                    let shown = crate::net::shown_address(address);
                    let right = x + MAIN_WIDTH / 2.0 + 2.0;
                    let button = b(right, y + 24.0, half, &shown, true, REJOIN_BUTTON);
                    buttons.push(button.identified("rejoin"));
                }
                for (i, (id, button)) in added.into_iter().enumerate() {
                    let mut added = b(
                        x,
                        y + 72.0 + i as f32 * 24.0,
                        MAIN_WIDTH,
                        &lang::get(button.label()),
                        true,
                        id,
                    )
                    .key(button.label());
                    if matches!(button.opens(), horizon_hooks::title::Opens::Mods) && i == 0 {
                        added = added.identified("mods");
                    }
                    buttons.push(added);
                }
                buttons.push(
                    b(
                        x,
                        y + 72.0 + shift,
                        MAIN_WIDTH / 2.0 - 2.0,
                        &lang::get_or("menu.options", "Options..."),
                        true,
                        3,
                    )
                    .identified("options")
                    .key("menu.options")
                    .does(crate::widgets::Action::Options),
                );
                buttons.push(
                    b(
                        x + MAIN_WIDTH / 2.0 + 2.0,
                        y + 72.0 + shift,
                        MAIN_WIDTH / 2.0 - 2.0,
                        &lang::get_or("menu.quit", "Quit Game"),
                        true,
                        2,
                    )
                    .identified("quit-game")
                    .key("menu.quit")
                    .does(crate::widgets::Action::Exit),
                );
                // CommonButtons' icon buttons; Horizon's Join a Friend (an
                // invite code) sits behind vanilla's Friends button.
                for (i, (key, plain, agent_id, id, icon)) in [
                    (
                        "gui.friends.open",
                        "Friends",
                        "friends",
                        5,
                        "friends/friends",
                    ),
                    (
                        "options.language",
                        "Language...",
                        "language",
                        6,
                        "icon/language",
                    ),
                    (
                        "options.accessibility",
                        "Accessibility Settings...",
                        "accessibility-settings",
                        7,
                        "icon/accessibility",
                    ),
                ]
                .into_iter()
                .enumerate()
                {
                    let mut button = b(
                        x + (MAIN_WIDTH - ICONS_WIDTH) / 2.0 + i as f32 * 24.0,
                        y + 96.0 + shift,
                        20.0,
                        &lang::get_or(key, plain),
                        id != 5 || crate::net::joins_friends(),
                        id,
                    )
                    .identified(agent_id)
                    .key(key);
                    button.icon = Some((icon, 15.0));
                    buttons.push(button);
                }
                if self.plain {
                    Self::as_minecraft(&mut buttons, w, h, &own);
                }
                buttons
            }
            Mode::Select { worlds, selected } => {
                let world = selected.and_then(|i| worlds.get(i));
                // SelectWorldScreen.updateButtonStatus: primaryActionMessage, canEdit, canRecreate.
                let corrupted = world.is_some_and(|w| w.corrupted);
                let editable = world.is_some_and(WorldEntry::can_edit);
                let (play, play_id) = if corrupted {
                    (
                        lang::get_or("recover_world.button", "Attempt to Recover"),
                        "attempt-to-recover",
                    )
                } else if world.is_some_and(|w| w.file_fixing) {
                    (
                        lang::get_or("selectWorld.upgrade_and_play", "Upgrade and Play"),
                        "upgrade-and-play",
                    )
                } else {
                    (
                        lang::get_or("selectWorld.select", "Play Selected World"),
                        "play-selected-world",
                    )
                };
                vec![
                    b(
                        (w / 2.0).floor() - 154.0,
                        h - 52.0,
                        150.0,
                        &play,
                        world.is_some_and(WorldEntry::can_play),
                        10,
                    )
                    .identified(play_id),
                    b(
                        (w / 2.0).floor() + 4.0,
                        h - 52.0,
                        150.0,
                        &lang::get_or("selectWorld.create", "Create New World"),
                        true,
                        11,
                    )
                    .identified("create-new-world"),
                    b(
                        (w / 2.0).floor() - 154.0,
                        h - 28.0,
                        71.0,
                        &lang::get_or("selectWorld.edit", "Edit"),
                        editable,
                        13,
                    )
                    .identified("edit"),
                    b(
                        (w / 2.0).floor() - 75.0,
                        h - 28.0,
                        71.0,
                        &lang::get_or("selectWorld.delete", "Delete"),
                        selected.is_some(),
                        14,
                    )
                    .identified("delete"),
                    b(
                        (w / 2.0).floor() + 4.0,
                        h - 28.0,
                        71.0,
                        &lang::get_or("selectWorld.recreate", "Re-Create"),
                        editable,
                        15,
                    )
                    .identified("re-create"),
                    b(
                        (w / 2.0).floor() + 83.0,
                        h - 28.0,
                        71.0,
                        &lang::get_or("gui.back", "Back"),
                        true,
                        12,
                    )
                    .identified("back")
                    .does(crate::widgets::Action::Back),
                ]
            }
            Mode::Create {
                creative, options, ..
            } => create_world::buttons(w, h, *creative, options, self.preset_data.is_some()),
            Mode::CreateFlat { flat, .. } => flat::buttons(w, h, flat),
            Mode::CreateBuffet { buffet, .. } => buffet::buttons(w, h, buffet),
            Mode::CreatePreset { .. } => vec![
                b(
                    w / 2.0 - 155.0,
                    h - 28.0,
                    150.0,
                    &lang::get("gui.done"),
                    true,
                    94,
                )
                .identified("done")
                .does(crate::widgets::Action::Done),
                b(
                    w / 2.0 + 5.0,
                    h - 28.0,
                    150.0,
                    &lang::get("gui.cancel"),
                    true,
                    95,
                )
                .identified("cancel")
                .does(crate::widgets::Action::Back),
            ],
            Mode::Edit {
                world,
                name,
                adopt_regions,
                ..
            } => {
                let x = (w / 2.0).floor() - 100.0;
                let top = edit_top(h);
                let mut buttons = vec![
                    b(
                        x,
                        top + 64.0,
                        200.0,
                        &lang::get_or("selectWorld.edit.resetIcon", "Reset Icon"),
                        self.saves.join(&world.folder).join("icon.png").is_file(),
                        30,
                    ),
                    b(
                        x,
                        top + 89.0,
                        200.0,
                        &lang::get_or("selectWorld.edit.openFolder", "Open World Folder"),
                        true,
                        31,
                    ),
                    b(
                        x,
                        top + 114.0,
                        200.0,
                        &lang::get_or("selectWorld.edit.backup", "Make Backup"),
                        true,
                        32,
                    ),
                    b(
                        x,
                        top + 139.0,
                        200.0,
                        &lang::get_or("selectWorld.edit.backupFolder", "Open Backups Folder"),
                        true,
                        33,
                    ),
                    b(
                        x,
                        top + 164.0,
                        200.0,
                        &lang::get_or("selectWorld.edit.optimize", "Optimize World"),
                        true,
                        34,
                    ),
                    b(
                        x,
                        top + 214.0,
                        98.0,
                        &lang::get_or("selectWorld.edit.save", "Save"),
                        // EditWorldScreen: `renameButton.active = !StringUtil.isBlank(name)`.
                        !horizon_core::java_character::is_blank(name),
                        35,
                    ),
                    b(
                        x + 102.0,
                        top + 214.0,
                        98.0,
                        &lang::get_or("gui.cancel", "Cancel"),
                        true,
                        36,
                    )
                    .does(crate::widgets::Action::Cancel),
                ];
                // Horizon's opt-in (arismoko/horizon#2554), in the row vanilla leaves empty above Save.
                if *adopt_regions {
                    buttons.push(b(
                        x,
                        top + 189.0,
                        200.0,
                        &lang::get("horizon.biome_regions.adopt.button"),
                        true,
                        98,
                    ));
                }
                buttons
            }
            Mode::AdoptBiomeRegions { .. } => {
                let y = confirm_top(h, self.message_lines.get())
                    + 41.0
                    + self.message_lines.get() as f32 * 9.0;
                vec![
                    b(
                        (w / 2.0).floor() - 152.0,
                        y,
                        150.0,
                        &lang::get("horizon.biome_regions.adopt.confirm"),
                        true,
                        99,
                    ),
                    b(
                        (w / 2.0).floor() + 2.0,
                        y,
                        150.0,
                        &lang::get_or("gui.cancel", "Cancel"),
                        true,
                        100,
                    )
                    .does(crate::widgets::Action::Back),
                ]
            }
            Mode::Delete { .. } => {
                let y = confirm_top(h, self.message_lines.get())
                    + 41.0
                    + self.message_lines.get() as f32 * 9.0;
                vec![
                    b(
                        (w / 2.0).floor() - 152.0,
                        y,
                        150.0,
                        &lang::get_or("selectWorld.deleteButton", "Delete"),
                        true,
                        37,
                    ),
                    b(
                        (w / 2.0).floor() + 2.0,
                        y,
                        150.0,
                        &lang::get_or("gui.cancel", "Cancel"),
                        true,
                        38,
                    )
                    .does(crate::widgets::Action::Cancel),
                ]
            }
            Mode::WorldRequest { .. } => {
                let area = world_request_layout((w, h));
                vec![
                    b(
                        area.yes_x,
                        area.buttons_y,
                        area.button_w,
                        &lang::get_or("gui.yes", "Yes"),
                        true,
                        104,
                    ),
                    b(
                        area.no_x,
                        area.buttons_y,
                        area.button_w,
                        &lang::get_or("gui.no", "No"),
                        true,
                        105,
                    ),
                ]
            }
            // ConfirmScreen's Yes and No under the question.
            Mode::ConfirmCreation { .. } => {
                let y = confirm_top(h, self.message_lines.get())
                    + 41.0
                    + self.message_lines.get() as f32 * 9.0;
                vec![
                    b(
                        (w / 2.0).floor() - 152.0,
                        y,
                        150.0,
                        &lang::get_or("gui.yes", "Yes"),
                        true,
                        106,
                    ),
                    b(
                        (w / 2.0).floor() + 2.0,
                        y,
                        150.0,
                        &lang::get_or("gui.no", "No"),
                        true,
                        107,
                    ),
                ]
            }
            Mode::GraphicsApi(prompt) => self.graphics_api_buttons(w, h, prompt),
            Mode::LowDiskSpace { .. } => {
                let y = confirm_top(h, self.message_lines.get())
                    + 41.0
                    + self.message_lines.get() as f32 * 9.0;
                vec![
                    b(
                        (w / 2.0).floor() - 152.0,
                        y,
                        150.0,
                        &lang::get_or("gui.continue", "Continue"),
                        true,
                        94,
                    ),
                    b(
                        (w / 2.0).floor() + 2.0,
                        y,
                        150.0,
                        &lang::get_or("gui.back", "Back"),
                        true,
                        95,
                    )
                    .does(crate::widgets::Action::Back),
                ]
            }
            Mode::MissingMods { .. } => {
                let (_, _, narrow) = missing_mods::layout(w, h);
                let button_width = if narrow { (w - 20.0).min(300.0) } else { 150.0 };
                let center = (w - button_width) / 2.0;
                let y = h - if narrow { 76.0 } else { 52.0 };
                vec![
                    // Don't Open is the default: first, and what Escape does.
                    b(
                        center,
                        y + if narrow { 48.0 } else { 24.0 },
                        button_width,
                        &lang::get("horizon.missing_mods.dont_open"),
                        true,
                        101,
                    )
                    .does(crate::widgets::Action::Cancel),
                    b(
                        if narrow {
                            center
                        } else {
                            (w / 2.0).floor() - 152.0
                        },
                        y,
                        button_width,
                        &lang::get("horizon.missing_mods.backup_open"),
                        true,
                        102,
                    ),
                    b(
                        if narrow {
                            center
                        } else {
                            (w / 2.0).floor() + 2.0
                        },
                        y + if narrow { 24.0 } else { 0.0 },
                        button_width,
                        &lang::get("horizon.missing_mods.open"),
                        true,
                        103,
                    ),
                ]
            }
            Mode::DatapackFailure { safe_failed, .. } => {
                let y = (h / 6.0).floor() + 96.0;
                let left = (w / 2.0).floor() - 155.0;
                let back = b(
                    if *safe_failed {
                        left + 80.0
                    } else {
                        left + 160.0
                    },
                    y,
                    150.0,
                    &lang::get_or("gui.back", "Back"),
                    true,
                    107,
                )
                .does(crate::widgets::Action::Back);
                if *safe_failed {
                    vec![back]
                } else {
                    let safe = lang::get_or("datapackFailure.safeMode", "Safe Mode");
                    vec![b(left, y, 150.0, &safe, true, 106), back]
                }
            }
            Mode::MissingBiomeRegions { .. } => {
                let y = confirm_top(h, self.message_lines.get())
                    + 41.0
                    + self.message_lines.get() as f32 * 9.0;
                vec![
                    b(
                        (w / 2.0).floor() - 152.0,
                        y,
                        150.0,
                        &lang::get("horizon.biome_regions.missing.open_vanilla"),
                        true,
                        96,
                    ),
                    b(
                        (w / 2.0).floor() + 2.0,
                        y,
                        150.0,
                        &lang::get("horizon.biome_regions.missing.dont_open"),
                        true,
                        97,
                    )
                    .does(crate::widgets::Action::Back),
                ]
            }
            Mode::Recover { issues, .. } => {
                let y = recover_buttons_top(h, self.message_lines.get());
                // The restore button is active only when level.dat is the broken one
                // and level.dat_old reads.
                vec![
                    b(
                        (w / 2.0).floor() - 60.0,
                        y,
                        120.0,
                        &lang::get_or("recover_world.restore", "Attempt to Restore"),
                        issues[0].is_some() && issues[1].is_none(),
                        90,
                    ),
                    b(
                        (w / 2.0).floor() - 60.0,
                        y + 28.0,
                        120.0,
                        &lang::get_or("gui.back", "Back"),
                        true,
                        91,
                    )
                    .does(crate::widgets::Action::Back),
                ]
            }
            Mode::Recovered { success: true, .. } => {
                let y = confirm_top(h, self.message_lines.get())
                    + 41.0
                    + self.message_lines.get() as f32 * 9.0;
                vec![
                    b(
                        (w / 2.0).floor() - 152.0,
                        y,
                        150.0,
                        &lang::get_or("gui.continue", "Continue"),
                        true,
                        92,
                    ),
                    b(
                        (w / 2.0).floor() + 2.0,
                        y,
                        150.0,
                        &lang::get_or("gui.back", "Back"),
                        true,
                        93,
                    )
                    .does(crate::widgets::Action::Back),
                ]
            }
            Mode::Recovered { success: false, .. } => {
                // AlertScreen.init: the button follows the text, kept inside the screen.
                let y = (90.0 + self.message_lines.get() as f32 * 9.0 + 12.0)
                    .max(h / 6.0 + 96.0)
                    .min(h - 24.0);
                vec![
                    b(
                        (w / 2.0).floor() - 75.0,
                        y,
                        150.0,
                        &lang::get_or("gui.back", "Back"),
                        true,
                        93,
                    )
                    .does(crate::widgets::Action::Back),
                ]
            }
            Mode::Error { alert, .. } => {
                let lines = self.message_lines.get();
                let y = if alert.is_some() {
                    // AlertScreen.init: the button follows the text, kept inside the screen.
                    (90.0 + lines as f32 * 9.0 + 12.0)
                        .max(h / 6.0 + 96.0)
                        .min(h - 24.0)
                } else {
                    confirm_top(h, lines) + 41.0 + lines as f32 * 9.0
                };
                vec![
                    b(
                        (w / 2.0).floor() - 75.0,
                        y,
                        150.0,
                        &lang::get_or("gui.back", "Back"),
                        true,
                        39,
                    )
                    .does(crate::widgets::Action::Back),
                ]
            }
            Mode::BackupBeforeUpgrade { .. } => {
                // BackupConfirmScreen.init: the buttons sit under the text at fixed offsets.
                let y = 109.0 + self.message_lines.get() as f32 * 9.0;
                vec![
                    b(
                        (w / 2.0).floor() - 155.0,
                        y,
                        150.0,
                        &lang::get_or(
                            "selectWorld.backupJoinConfirmButton",
                            "Create Backup and Load",
                        ),
                        true,
                        40,
                    ),
                    b(
                        (w / 2.0).floor() + 5.0,
                        y,
                        150.0,
                        &lang::get_or("selectWorld.backupJoinSkipButton", "I Know What I'm Doing!"),
                        true,
                        41,
                    ),
                    b(
                        (w / 2.0).floor() - 75.0,
                        y + 24.0,
                        150.0,
                        &lang::get_or("gui.cancel", "Cancel"),
                        true,
                        42,
                    )
                    .does(crate::widgets::Action::Cancel),
                ]
            }
            Mode::OptimizeConfirm { .. } => {
                // BackupConfirmScreen.init with the Erase Cached Data box: the buttons sit
                // under the text at fixed offsets.
                let y = 100.0 + (self.message_lines.get() as f32 + 1.0) * 9.0;
                vec![
                    b(
                        (w / 2.0).floor() - 155.0,
                        y,
                        150.0,
                        &lang::get_or(
                            "optimizeWorld.confirm.proceed",
                            "Create Backup and Optimize",
                        ),
                        true,
                        43,
                    ),
                    b(
                        (w / 2.0).floor() + 5.0,
                        y,
                        150.0,
                        &lang::get_or("selectWorld.backupJoinSkipButton", "I Know What I'm Doing!"),
                        true,
                        44,
                    ),
                    b(
                        (w / 2.0).floor() - 75.0,
                        y + 24.0,
                        150.0,
                        &lang::get_or("gui.cancel", "Cancel"),
                        true,
                        45,
                    )
                    .does(crate::widgets::Action::Cancel),
                ]
            }
            // No `does`: Escape is inert here on purpose, so B is too. A on the button stops it.
            Mode::Optimize { .. } => vec![b(
                (w / 2.0).floor() - 100.0,
                (h / 4.0).floor() + 150.0,
                200.0,
                &lang::get_or("gui.cancel", "Cancel"),
                true,
                46,
            )],
            Mode::MultiplayerWarning { .. } => {
                let lines = self.message_lines.get();
                let y = warning_top(h, lines) + 82.0 + lines as f32 * 9.0;
                vec![
                    b(
                        (w / 2.0).floor() - 154.0,
                        y,
                        150.0,
                        &lang::get_or("gui.proceed", "Proceed"),
                        true,
                        70,
                    ),
                    b(
                        (w / 2.0).floor() + 4.0,
                        y,
                        150.0,
                        &lang::get_or("gui.back", "Back"),
                        true,
                        71,
                    )
                    .does(crate::widgets::Action::Back),
                ]
            }
            Mode::Onboarding(_) => self.onboarding_buttons(w, h),
            Mode::BanNotice(_) => {
                // ConfirmLinkScreen.addButtons: Open in Browser, Copy to Clipboard, then the
                // notice's Acknowledge, 100 wide each.
                let labels = [
                    lang::get_or("chat.link.open", "Open in Browser"),
                    lang::get_or("chat.copy", "Copy to Clipboard"),
                    lang::get_or("gui.acknowledge", "Acknowledge"),
                ];
                let positions = self.ban_buttons.get();
                (0..3)
                    .map(|i| {
                        b(
                            positions[i].0,
                            positions[i].1,
                            100.0,
                            &labels[i],
                            true,
                            120 + i as u8,
                        )
                    })
                    .collect()
            }
            Mode::Backup { .. } => Vec::new(),
            Mode::Multiplayer(screen) => screen
                .buttons(w, h)
                .into_iter()
                .map(|(x, y, bw, label, enabled, id)| {
                    let mut button = b(x, y, bw, &label, enabled, id);
                    button.action = crate::multiplayer::button_action(id);
                    button
                })
                .collect(),
            Mode::Realms(screen) => screen
                .buttons(w, h)
                .into_iter()
                .map(|(x, y, bw, label, enabled, id, icon)| {
                    let mut btn = b(x, y, bw, &label, enabled, id);
                    btn.icon = icon;
                    btn
                })
                .collect(),
        }
    }
}
