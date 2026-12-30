//! A volume for the sounds that get on one's nerves, and for any other by its name. A port of
//! SoundTweaks (Polyfrost, GPL-3.0).
use mod_api::{
    ClientHost, Hooks, LoopContext, PlaySoundEvent, Registrar, RegistrationContext,
    RenderFramePreEvent, SettingChangedEvent,
};
use vision_config::{Category, Opt, Page, clock, settings};

macro_rules! sounds {
    ($($name:ident $title:literal $group:literal $starts:expr;)*) => {
        settings! {
            pub struct Sounds in SOUNDS = ("vision_sound_volumes", "Sound Volumes", "", Category::Utility) {
                $($name: f32 = 100.0 => Opt::slider($title, 0.0, 200.0).step(5.0).at("General", $group),)*
                more: String = String::new() => Opt::text("Others")
                    .about("Names of sounds with their volume, such as entity.bat=0, block.lava.pop=30. A name goes for every sound that starts with it.")
                    .at("General", "By name"),
            }
        }

        impl Sounds {
            /// The volume of the sound `id`, in percent.
            fn volume(&self, id: &str) -> f32 {
                let id = id.strip_prefix("minecraft:").unwrap_or(id);
                let named = self.more.split([',', ';']).filter_map(|one| {
                    let (name, percent) = one.split_once('=')?;
                    let name = name.trim();
                    let name = name.strip_prefix("minecraft:").unwrap_or(name);
                    let percent = percent.trim().trim_end_matches('%').parse::<f32>().ok()?;
                    (!name.is_empty() && percent.is_finite() && id.starts_with(name))
                        .then_some((name.len(), percent.clamp(0.0, 200.0)))
                });
                // The longest name says the most about the sound.
                if let Some((_, percent)) = named.max_by_key(|(long, _)| *long) {
                    return percent;
                }
                $(if ($starts as &[&str]).iter().any(|start| id.starts_with(start)) {
                    return self.$name;
                })*
                100.0
            }
        }
    };
}

sounds! {
    rain "Rain" "World" &["weather.rain"];
    thunder "Thunder" "World" &["entity.lightning_bolt"];
    portal "Nether portals" "World" &["block.portal"];
    water "Water and lava" "World" &["block.water", "block.lava", "ambient.underwater"];
    cave "Cave noises" "World" &["ambient.cave"];
    fire "Fire" "World" &["block.fire", "block.campfire", "block.furnace"];
    beacon "Beacons and conduits" "Blocks" &["block.beacon", "block.conduit"];
    anvil "Anvils" "Blocks" &["block.anvil"];
    note "Note blocks" "Blocks" &["block.note_block"];
    piston "Pistons" "Blocks" &["block.piston"];
    doors "Doors and chests" "Blocks" &["block.chest", "block.wooden_door", "block.iron_door", "block.wooden_trapdoor", "block.iron_trapdoor", "block.shulker_box", "block.barrel"];
    villager "Villagers" "Mobs" &["entity.villager", "entity.wandering_trader"];
    enderman "Endermen" "Mobs" &["entity.enderman"];
    ghast "Ghasts" "Mobs" &["entity.ghast"];
    animals "Farm animals" "Mobs" &["entity.cow", "entity.pig.", "entity.sheep", "entity.chicken"];
    minecart "Minecarts" "Mobs" &["entity.minecart"];
    hurt "Being hurt" "You" &["entity.player.hurt"];
    attack "Hitting" "You" &["entity.player.attack"];
    xp "Experience" "You" &["entity.experience_orb", "entity.player.levelup"];
    totem "Totems" "You" &["item.totem"];
    elytra "Elytra" "You" &["item.elytra"];
    explosion "Explosions" "World" &["entity.generic.explode", "entity.tnt", "entity.firework_rocket"];
}
static PAGE: Page = Page::new(&SOUNDS);

#[derive(Default)]
pub struct Mod;

#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, registrar: &mut dyn Registrar, _: &RegistrationContext) {
        PAGE.register(registrar);
    }

    fn setting_changed(&self, _: &mut dyn ClientHost, _: &mut SettingChangedEvent<'_>) {
        PAGE.changed();
    }

    fn render_frame_pre(&self, host: &mut dyn ClientHost, event: &mut RenderFramePreEvent) {
        clock::advance(event.elapsed);
        PAGE.sync(host);
    }

    fn play_sound(&self, _: &dyn LoopContext, event: &mut PlaySoundEvent<'_>) {
        let percent = SOUNDS.get().volume(&event.original.identifier);
        if percent <= 0.0 && event.starting {
            *event.sound = None;
        } else if let Some(sound) = event.sound {
            sound.volume *= percent / 100.0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sound_has_the_volume_of_what_it_is() {
        let set = Sounds {
            rain: 20.0,
            more: "entity.bat = 0, minecraft:entity.bat.death=50%, nonsense, =3".into(),
            ..Sounds::default()
        };
        assert_eq!(set.volume("minecraft:weather.rain.above"), 20.0);
        assert_eq!(set.volume("minecraft:entity.bat.ambient"), 0.0);
        assert_eq!(set.volume("minecraft:entity.bat.death"), 50.0);
        assert_eq!(set.volume("minecraft:block.stone.step"), 100.0);
    }
}
