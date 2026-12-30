//! Vision's name tags (`vision_mods::nametags`): pings, the player's own name and what a server
//! hangs over their head. What they look like is up to `names.rs`.
use super::{Game, names::Ink};
use horizon_client::{hud::HudBatch, mobs::Mob, scoreboard as sb, text::Text};
use vision_client::mods::nametags::{self, Style};

/// How far from a player's middle, and above their head, a name a server hangs over them is.
const AROUND: f64 = 0.75;
const OVER: f64 = 1.25;

/// Whether Minecraft hides the player's own name from themself, were it to show it at all.
pub(super) fn own_name_hidden(team: Option<&sb::Team>, ridden: bool) -> bool {
    use sb::Visibility::{HideForOwnTeam, Never};
    team.map_or(ridden, |t| {
        matches!(t.nametag_visibility, Never | HideForOwnTeam)
    })
}

impl Game<'_> {
    /// Whether Vision's logo goes before the name of the player `m`, who plays it too.
    pub(super) fn vision_marks(&self, m: &Mob, own: bool) -> bool {
        (own || m.extra.plays_vision) && vision_client::marks_names()
    }
    /// The name a server gave the player, which only its player list has.
    pub(super) fn vision_nickname(&self) -> Option<String> {
        let remote = self.remote.as_ref()?;
        let listed = &remote.tab_players.get(&remote.profile)?.name;
        (*listed != self.own_profile_name() && nametags::is_username(listed))
            .then(|| listed.clone())
    }

    /// A name as the mod has it, with the ping of the `player` it belongs to, and what goes on a
    /// line of its own above it.
    pub(super) fn vision_name(
        &self,
        look: &Style,
        name: Text,
        player: Option<u32>,
    ) -> (Text, Option<Text>) {
        let name = if look.recolour {
            name.map_styles(|style| style.color = None)
        } else {
            name
        };
        let latency = |id| {
            let uuid = self.remote_player_uuid(id)?;
            Some(self.remote.as_ref()?.tab_players.get(&uuid)?.latency)
        };
        let ping = player
            .filter(|_| look.pings())
            .and_then(latency)
            .and_then(|ms| look.ping(ms));
        let Some(ping) = ping else {
            return (name, None);
        };
        let text = Text::colored(ping.text, ping.colour);
        if ping.above {
            (name, Some(text))
        } else {
            (name.append(Text::literal(" ")).append(text), None)
        }
    }

    /// Whether the server draws a name tag of its own over the player `m`. Where it `hides`
    /// Minecraft's any text there counts, for it may show a nickname; otherwise it has to say
    /// their name.
    pub(super) fn vision_named_by_server(&self, m: &Mob, name: &str, hides: bool) -> bool {
        let tall = f64::from(m.height());
        let near = |at: glam::DVec3| {
            (at.x - m.position.x).abs() <= AROUND
                && (at.z - m.position.z).abs() <= AROUND
                && (m.position.y + tall * 0.5..=m.position.y + tall + OVER).contains(&at.y)
        };
        let me = self.remote.as_ref().map(|r| r.entity_id as u32);
        let account = self.own_profile_name();
        let says = |text: &str, vehicle: Option<u32>| {
            if hides {
                // What rides another player is that player's.
                let theirs = vehicle
                    .is_some_and(|v| Some(v) != me && v != m.id && self.is_level_player(v as i32));
                !text.trim().is_empty() && !theirs
            } else {
                nametags::names(text, name) || nametags::names(text, &account)
            }
        };
        let displays = self.text_displays.values().any(|d| {
            d.says()
                .is_some_and(|(at, text)| near(at) && says(&text, d.vehicle))
        });
        displays
            || self.armor_stands.iter().any(|a| {
                let foot = glam::DVec3::new(a.position.x, a.position.y, a.position.z);
                let head = foot + glam::DVec3::Y * f64::from(a.box_size().1);
                let text = a.custom_name.as_ref().filter(|_| a.name_visible);
                text.is_some_and(|text| {
                    (near(foot) || near(head)) && says(&text.plain(), a.vehicle)
                })
            })
    }

    /// The player's name tag over their picture in the inventory, whose middle is at `centre`.
    pub(super) fn vision_preview_name(&self, batch: &mut HudBatch, centre: [f32; 2], size: f32) {
        let Some(look) = nametags::style().filter(|look| look.inventory) else {
            return;
        };
        let Some(m) = self.player_model.as_ref() else {
            return;
        };
        let name = self
            .vision_nickname()
            .unwrap_or_else(|| self.own_profile_name());
        let shown = match self.score.board.players_team(&name) {
            Some(team) => team.formatted_name(Text::untrusted(&*name)),
            None => Text::untrusted(&*name),
        };
        let (name, above) = self.vision_name(&look, shown, Some(m.id));
        let tall = if m.extra.crouching { 1.5 } else { 1.8f32 };
        let unit = super::names::NAME_TAG_UNIT * size * look.scale;
        let top = centre[1] - (tall / 2.0 + 0.5) * size;
        let mut text = HudBatch::scratch([1, 1]);
        let ink = Ink::of(&look, 0xFF, true, false);
        let lines = [(Some(name), 0.0), (above, look.line_gap())];
        for (line, raised) in lines {
            if let Some(line) = line {
                ink.draw(&mut text, &self.gui.atlas, &line, -look.height - raised);
            }
        }
        for v in &mut text.vertices {
            v.pos = [centre[0] + v.pos[0] * unit, top + v.pos[1] * unit];
        }
        batch.vertices.append(&mut text.vertices);
        batch.patches.append(&mut text.patches);
    }
}
