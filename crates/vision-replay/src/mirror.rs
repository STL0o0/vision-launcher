//! What the server said that is neither in the world's blocks nor one of its entities, as it
//! stands: the scoreboard, the tab list, boss bars, the border, maps, the player's own state. A
//! snapshot of the world repeats it, since the packets themselves came long before.
use horizon_protocol::{
    entity_data::Value,
    packets::play::{
        AttributeSnapshot, BossAction, BossEvent, Clientbound as C, Distance, InitializeBorder,
        MapItemData, MapPatch, PlayerInfo, PlayerInfoUpdate, SetDisplayObjective, SetEntityData,
        SetObjective, SetPlayerTeam, SetScore, TeamParameters, UpdateAttributes, UpdateMobEffect,
    },
};
use std::collections::{BTreeMap, BTreeSet};

const ADD: i8 = 0;
const REMOVE: i8 = 1;
const CHANGE: i8 = 2;
const JOIN: i8 = 3;
const LEAVE: i8 = 4;
/// `ClientboundPlayerInfoUpdatePacket`: a new entry, and each thing an entry can have.
const ADD_PLAYER: u8 = 1;
const MAP_SIDE: usize = 128;
/// What a server can make this keep of one kind.
const MOST: usize = 8192;

#[derive(Clone, Debug)]
struct Team {
    parameters: TeamParameters,
    players: BTreeSet<String>,
}

#[derive(Clone, Debug)]
struct Map {
    item: MapItemData,
    colors: Option<Vec<u8>>,
}

#[derive(Clone, Debug, Default)]
pub struct Mirror {
    /// This player's entity.
    own: i32,
    objectives: BTreeMap<String, SetObjective>,
    shown: BTreeMap<i32, String>,
    scores: BTreeMap<(String, String), SetScore>,
    teams: BTreeMap<String, Team>,
    players: BTreeMap<u128, PlayerInfo>,
    bosses: Vec<(u128, BossAction)>,
    border: Option<InitializeBorder>,
    maps: BTreeMap<i32, Map>,
    /// Each effect with the tick it came in.
    effects: BTreeMap<(i32, i32), (UpdateMobEffect, i32)>,
    data: Vec<(u8, i32, Value)>,
    attributes: Vec<AttributeSnapshot>,
    /// Packets of which the last one holds, by what they set.
    last: BTreeMap<u8, C>,
}

/// The slot in [`Mirror::last`] of a packet that replaces the one before it.
fn slot(packet: &C) -> Option<u8> {
    Some(match packet {
        C::UpdateTags(_) => 0,
        C::ChangeDifficulty(_) => 1,
        C::GameRuleValues(_) => 2,
        C::SetSimulationDistance(_) => 3,
        C::SetDefaultSpawnPosition(_) => 4,
        C::PlayerAbilities(_) => 5,
        C::TabList(_) => 6,
        C::TickingState(_) => 7,
        C::ServerData(_) => 8,
        _ => return None,
    })
}

fn keep<K: Ord, V>(map: &mut BTreeMap<K, V>, key: K, value: V) {
    if map.len() < MOST || map.contains_key(&key) {
        map.insert(key, value);
    }
}

impl Mirror {
    /// Takes in a packet of the tick `now`.
    pub fn apply(&mut self, packet: &C, now: i32) {
        if let Some(slot) = slot(packet) {
            self.last.insert(slot, packet.clone());
            return;
        }
        match packet {
            C::Login(p) => {
                *self = Self {
                    own: p.player_id,
                    // The configuration's tags stay until the next.
                    last: (self.last.remove(&0).into_iter())
                        .map(|tags| (0, tags))
                        .collect(),
                    ..Self::default()
                };
            }
            C::Respawn(_) => {
                self.effects.clear();
                self.data.clear();
                self.attributes.clear();
                self.last.remove(&5);
            }
            C::SetObjective(p) => match p.method {
                REMOVE => {
                    self.objectives.remove(&p.name);
                    self.scores.retain(|(objective, _), _| *objective != p.name);
                    self.shown.retain(|_, objective| *objective != p.name);
                }
                _ => {
                    let made = SetObjective {
                        method: ADD,
                        ..p.clone()
                    };
                    keep(&mut self.objectives, p.name.clone(), made);
                }
            },
            C::SetDisplayObjective(p) => {
                if p.objective.is_empty() {
                    self.shown.remove(&p.slot);
                } else {
                    keep(&mut self.shown, p.slot, p.objective.clone());
                }
            }
            C::SetScore(p) => {
                let key = (p.objective.clone(), p.owner.clone());
                keep(&mut self.scores, key, p.clone());
            }
            C::ResetScore(p) => {
                self.scores.retain(|(objective, owner), _| {
                    *owner != p.owner || p.objective.as_ref().is_some_and(|o| o != objective)
                });
            }
            C::SetPlayerTeam(p) => self.team(p),
            C::PlayerInfoUpdate(p) => {
                for entry in &p.entries {
                    self.player(p.actions, entry);
                }
            }
            C::PlayerInfoRemove(p) => {
                for uuid in &p.uuids {
                    self.players.remove(uuid);
                }
            }
            C::BossEvent(p) => self.boss(p),
            C::InitializeBorder(p) => self.border = Some(p.clone()),
            C::SetBorderCenter(p) => {
                if let Some(b) = &mut self.border {
                    (b.center_x, b.center_z) = (p.x, p.z);
                }
            }
            C::SetBorderSize(p) => {
                if let Some(b) = &mut self.border {
                    (b.old_size, b.new_size, b.lerp_time) = (p.size, p.size, 0);
                }
            }
            C::SetBorderLerpSize(p) => {
                if let Some(b) = &mut self.border {
                    // Where it is now isn't kept: a replay that begins here has it arrived.
                    (b.old_size, b.new_size, b.lerp_time) = (p.new_size, p.new_size, 0);
                }
            }
            C::SetBorderWarningDelay(p) => {
                if let Some(b) = &mut self.border {
                    b.warning_time = p.delay;
                }
            }
            C::SetBorderWarningDistance(p) => {
                if let Some(b) = &mut self.border {
                    b.warning_blocks = p.blocks;
                }
            }
            C::MapItemData(p) => self.map(p),
            C::UpdateMobEffect(p) => {
                keep(&mut self.effects, (p.id, p.effect), (p.clone(), now));
            }
            C::RemoveMobEffect(p) => {
                self.effects.remove(&(p.id, p.effect));
            }
            C::RemoveEntities(p) => {
                let own = self.own;
                self.effects
                    .retain(|(id, _), _| *id == own || !p.ids.contains(id));
            }
            C::SetEntityData(p) if p.id == self.own => {
                for value in &p.values {
                    match self.data.iter_mut().find(|v| v.0 == value.0) {
                        Some(held) => held.clone_from(value),
                        None => self.data.push(value.clone()),
                    }
                }
            }
            C::UpdateAttributes(p) if p.id == self.own => {
                for value in &p.values {
                    let mut held = self.attributes.iter_mut();
                    match held.find(|v| v.attribute == value.attribute) {
                        Some(held) => held.clone_from(value),
                        None => self.attributes.push(value.clone()),
                    }
                }
            }
            _ => {}
        }
    }

    fn team(&mut self, p: &SetPlayerTeam) {
        let joins = p.method == ADD || p.method == JOIN;
        match (p.method, &p.parameters) {
            (ADD, Some(parameters)) => {
                let team = Team {
                    parameters: parameters.clone(),
                    players: BTreeSet::new(),
                };
                keep(&mut self.teams, p.name.clone(), team);
            }
            (CHANGE, Some(parameters)) => {
                if let Some(team) = self.teams.get_mut(&p.name) {
                    team.parameters = parameters.clone();
                }
            }
            (REMOVE, _) => {
                self.teams.remove(&p.name);
            }
            (LEAVE, _) => {
                if let Some(team) = self.teams.get_mut(&p.name) {
                    team.players.retain(|name| !p.players.contains(name));
                }
            }
            _ => {}
        }
        if joins {
            // A player is in one team.
            for team in self.teams.values_mut() {
                for name in &p.players {
                    team.players.remove(name);
                }
            }
            if let Some(team) = self.teams.get_mut(&p.name) {
                team.players.extend(p.players.iter().cloned());
            }
        }
    }

    fn player(&mut self, actions: u8, entry: &PlayerInfo) {
        if actions & ADD_PLAYER != 0 && !self.players.contains_key(&entry.uuid) {
            let new = PlayerInfo {
                uuid: entry.uuid,
                name: entry.name.clone(),
                properties: entry.properties.clone(),
                ..PlayerInfo::default()
            };
            keep(&mut self.players, entry.uuid, new);
        }
        let Some(held) = self.players.get_mut(&entry.uuid) else {
            return;
        };
        fn put<T: Clone>(held: &mut Option<T>, new: &Option<T>) {
            if new.is_some() {
                held.clone_from(new);
            }
        }
        put(&mut held.game_mode, &entry.game_mode);
        put(&mut held.listed, &entry.listed);
        put(&mut held.latency, &entry.latency);
        put(&mut held.display_name, &entry.display_name);
        put(&mut held.list_order, &entry.list_order);
        put(&mut held.show_hat, &entry.show_hat);
    }

    fn boss(&mut self, p: &BossEvent) {
        let at = self.bosses.iter().position(|b| b.0 == p.id);
        let (at, held) = match (&p.action, at) {
            (BossAction::Add { .. }, Some(at)) => {
                self.bosses[at].1 = p.action.clone();
                return;
            }
            (BossAction::Add { .. }, None) => {
                if self.bosses.len() < MOST {
                    self.bosses.push((p.id, p.action.clone()));
                }
                return;
            }
            (_, None) => return,
            (_, Some(at)) => (at, &mut self.bosses[at].1),
        };
        let BossAction::Add {
            name,
            progress,
            color,
            overlay,
            darken,
            music,
            fog,
        } = held
        else {
            return;
        };
        match &p.action {
            BossAction::Remove => {
                self.bosses.remove(at);
            }
            BossAction::UpdateProgress { progress: new } => *progress = *new,
            BossAction::UpdateName { name: new } => name.clone_from(new),
            BossAction::UpdateStyle {
                color: c,
                overlay: o,
            } => (*color, *overlay) = (*c, *o),
            BossAction::UpdateProperties {
                darken: d,
                music: m,
                fog: f,
            } => (*darken, *music, *fog) = (*d, *m, *f),
            BossAction::Add { .. } => {}
        }
    }

    fn map(&mut self, p: &MapItemData) {
        if self.maps.len() >= MOST && !self.maps.contains_key(&p.map_id) {
            return;
        }
        let map = self.maps.entry(p.map_id).or_insert_with(|| Map {
            item: MapItemData {
                patch: None,
                ..p.clone()
            },
            colors: None,
        });
        (map.item.scale, map.item.locked) = (p.scale, p.locked);
        if p.decorations.is_some() {
            map.item.decorations.clone_from(&p.decorations);
        }
        if let Some(patch) = &p.patch {
            let colors = map
                .colors
                .get_or_insert_with(|| vec![0; MAP_SIDE * MAP_SIDE]);
            for (i, color) in patch.colors.iter().enumerate() {
                let width = patch.width.max(1) as usize;
                let x = patch.start_x as usize + i % width;
                let y = patch.start_y as usize + i / width;
                if x < MAP_SIDE && y < MAP_SIDE {
                    colors[y * MAP_SIDE + x] = *color;
                }
            }
        }
    }

    /// The packets that say it all again, to a client that just logged in.
    pub fn packets(&self) -> Vec<C> {
        let mut out: Vec<C> = self.last.values().cloned().collect();
        out.extend(self.border.clone().map(C::InitializeBorder));
        if !self.players.is_empty() {
            out.push(C::PlayerInfoUpdate(PlayerInfoUpdate {
                // Everything but the chat keys, which nothing in a replay is signed with.
                actions: !2,
                entries: (self.players.values().cloned())
                    .map(|p| PlayerInfo {
                        name: Some(p.name.unwrap_or_default()),
                        game_mode: Some(p.game_mode.unwrap_or_default()),
                        listed: Some(p.listed.unwrap_or_default()),
                        latency: Some(p.latency.unwrap_or_default()),
                        display_name: Some(p.display_name.unwrap_or_default()),
                        list_order: Some(p.list_order.unwrap_or_default()),
                        show_hat: Some(p.show_hat.unwrap_or_default()),
                        ..p
                    })
                    .collect(),
            }));
        }
        out.extend(self.objectives.values().cloned().map(C::SetObjective));
        out.extend(self.shown.iter().map(|(slot, objective)| {
            C::SetDisplayObjective(SetDisplayObjective {
                slot: *slot,
                objective: objective.clone(),
            })
        }));
        out.extend(self.scores.values().cloned().map(C::SetScore));
        out.extend(self.teams.iter().map(|(name, team)| {
            C::SetPlayerTeam(SetPlayerTeam {
                name: name.clone(),
                method: ADD,
                parameters: Some(team.parameters.clone()),
                players: team.players.iter().cloned().collect(),
            })
        }));
        out.extend(self.bosses.iter().map(|(id, action)| {
            C::BossEvent(BossEvent {
                id: *id,
                action: action.clone(),
            })
        }));
        out.extend(self.maps.values().map(|map| {
            let side = MAP_SIDE as i32;
            C::MapItemData(MapItemData {
                patch: map.colors.clone().map(|colors| MapPatch {
                    start_x: 0,
                    start_y: 0,
                    width: side,
                    height: side,
                    colors,
                }),
                ..map.item.clone()
            })
        }));
        out
    }

    /// The same of this player and of the entities' effects: these need the entities there.
    pub fn entity_packets(&self, now: i32) -> Vec<C> {
        let mut out = Vec::new();
        if !self.data.is_empty() {
            out.push(C::SetEntityData(SetEntityData {
                id: self.own,
                values: self.data.clone(),
            }));
        }
        if !self.attributes.is_empty() {
            out.push(C::UpdateAttributes(UpdateAttributes {
                id: self.own,
                values: self.attributes.clone(),
            }));
        }
        for (effect, since) in self.effects.values() {
            let left = effect.duration - (now - since);
            let endless = effect.duration < 0;
            if endless || left > 0 {
                out.push(C::UpdateMobEffect(UpdateMobEffect {
                    duration: if endless { effect.duration } else { left },
                    ..effect.clone()
                }));
            }
        }
        out
    }

    pub fn own(&self) -> i32 {
        self.own
    }
}

/// How far the client of the recording saw.
pub fn radius(distance: i32) -> C {
    C::SetChunkCacheRadius(Distance { distance })
}

#[cfg(test)]
mod tests {
    use super::*;
    use horizon_core::nbt::Tag;
    use horizon_protocol::packets::play::{MapDecoration, PlayerInfoRemove, ResetScore};

    fn text(text: &str) -> Tag {
        Tag::String(text.into())
    }
    fn objective(name: &str, method: i8) -> C {
        C::SetObjective(SetObjective {
            name: name.into(),
            method,
            display: Some((text(name), 0, None)),
        })
    }
    fn score(owner: &str, value: i32) -> C {
        C::SetScore(SetScore {
            owner: owner.into(),
            objective: "kills".into(),
            score: value,
            display: None,
            number_format: None,
        })
    }
    fn team(method: i8, name: &str, players: &[&str]) -> C {
        C::SetPlayerTeam(SetPlayerTeam {
            name: name.into(),
            method,
            parameters: (method == ADD).then(|| TeamParameters {
                display_name: text(name),
                prefix: text(""),
                suffix: text(""),
                name_tag_visibility: 0,
                collision_rule: 0,
                color: None,
                options: 0,
            }),
            players: players.iter().map(|p| (*p).to_owned()).collect(),
        })
    }
    fn told(packets: &[C]) -> Mirror {
        let mut mirror = Mirror::default();
        for packet in packets {
            mirror.apply(packet, 0);
        }
        mirror
    }
    /// A mirror told what another says holds the same.
    fn again(mirror: &Mirror) {
        let said = [mirror.packets(), mirror.entity_packets(0)].concat();
        let mut copy = told(&said);
        copy.own = mirror.own;
        assert_eq!(
            format!("{:?}", copy.packets()),
            format!("{:?}", mirror.packets())
        );
    }

    #[test]
    fn a_removed_objective_takes_its_scores_along() {
        let shown = C::SetDisplayObjective(SetDisplayObjective {
            slot: 1,
            objective: "kills".into(),
        });
        let mut packets = vec![
            objective("kills", ADD),
            shown,
            score("Alex", 1),
            score("Alex", 3),
        ];
        let mirror = told(&packets);
        assert!(mirror.packets().contains(&score("Alex", 3)));
        assert!(!mirror.packets().contains(&score("Alex", 1)));
        again(&mirror);
        let mut reset = mirror.clone();
        let of = |objective: Option<&str>| {
            C::ResetScore(ResetScore {
                owner: "Alex".into(),
                objective: objective.map(Into::into),
            })
        };
        reset.apply(&of(Some("deaths")), 0);
        assert_eq!(reset.scores.len(), 1);
        reset.apply(&of(None), 0);
        assert!(reset.scores.is_empty());
        packets.push(objective("kills", REMOVE));
        assert!(told(&packets).packets().is_empty());
    }

    #[test]
    fn a_player_is_in_one_team() {
        let mirror = told(&[
            team(ADD, "red", &["Alex", "Steve"]),
            team(ADD, "blue", &[]),
            team(JOIN, "blue", &["Alex"]),
            team(LEAVE, "red", &["Nobody"]),
        ]);
        assert_eq!(mirror.teams["red"].players, ["Steve".to_owned()].into());
        assert_eq!(mirror.teams["blue"].players, ["Alex".to_owned()].into());
        again(&mirror);
    }

    #[test]
    fn a_players_entry_keeps_what_later_updates_leave_out() {
        let update = |actions, entry| {
            C::PlayerInfoUpdate(PlayerInfoUpdate {
                actions,
                entries: vec![entry],
            })
        };
        let add = PlayerInfo {
            uuid: 7,
            name: Some("Alex".into()),
            listed: Some(true),
            ..PlayerInfo::default()
        };
        let ping = PlayerInfo {
            uuid: 7,
            latency: Some(40),
            ..PlayerInfo::default()
        };
        let stranger = PlayerInfo {
            uuid: 8,
            ..ping.clone()
        };
        let mut mirror = told(&[update(9, add), update(16, ping), update(16, stranger)]);
        again(&mirror);
        let entry = &mirror.players[&7];
        assert_eq!(entry.name.as_deref(), Some("Alex"));
        assert_eq!((entry.listed, entry.latency), (Some(true), Some(40)));
        assert_eq!(mirror.players.len(), 1);
        let encoded = mirror.packets()[0].encode();
        assert!(encoded.len() > 16, "the packet can be written");
        mirror.apply(&C::PlayerInfoRemove(PlayerInfoRemove { uuids: vec![7] }), 0);
        assert!(mirror.packets().is_empty());
    }

    #[test]
    fn a_boss_bar_is_told_as_it_stands() {
        let event = |action| C::BossEvent(BossEvent { id: 1, action });
        let add = BossAction::Add {
            name: text("Dragon"),
            progress: 1.0,
            color: 0,
            overlay: 0,
            darken: false,
            music: false,
            fog: false,
        };
        let mut mirror = told(&[
            event(add),
            event(BossAction::UpdateProgress { progress: 0.5 }),
            event(BossAction::UpdateStyle {
                color: 2,
                overlay: 1,
            }),
        ]);
        again(&mirror);
        let BossAction::Add {
            progress, color, ..
        } = &mirror.bosses[0].1
        else {
            panic!("a bar");
        };
        assert_eq!((*progress, *color), (0.5, 2));
        mirror.apply(&event(BossAction::Remove), 0);
        assert!(mirror.packets().is_empty());
    }

    #[test]
    fn map_patches_are_put_together() {
        let map = |start_x, colors: &[u8], decorations: Option<Vec<MapDecoration>>| {
            C::MapItemData(MapItemData {
                map_id: 3,
                scale: 0,
                locked: false,
                decorations,
                patch: Some(MapPatch {
                    start_x,
                    start_y: 1,
                    width: colors.len() as i32,
                    height: 1,
                    colors: colors.to_vec(),
                }),
            })
        };
        let mirror = told(&[map(0, &[1, 2], Some(vec![])), map(1, &[9, 8], None)]);
        again(&mirror);
        let packets = mirror.packets();
        let [C::MapItemData(item)] = packets.as_slice() else {
            panic!("one map: {packets:?}");
        };
        let colors = &item.patch.as_ref().unwrap().colors;
        assert_eq!(colors[MAP_SIDE..MAP_SIDE + 4], [1, 9, 8, 0]);
        assert_eq!(item.decorations, Some(vec![]));
    }

    #[test]
    fn effects_run_out() {
        let effect = |effect, duration| {
            C::UpdateMobEffect(UpdateMobEffect {
                id: 0,
                effect,
                amplifier: 1,
                duration,
                flags: 0,
            })
        };
        let mirror = told(&[effect(1, 100), effect(2, -1)]);
        let left = |now| {
            let packets = mirror.entity_packets(now);
            let durations = packets.iter().map(|p| match p {
                C::UpdateMobEffect(p) => p.duration,
                _ => 0,
            });
            durations.collect::<Vec<_>>()
        };
        assert_eq!(left(40), [60, -1]);
        assert_eq!(left(100), [-1]);
    }
}
