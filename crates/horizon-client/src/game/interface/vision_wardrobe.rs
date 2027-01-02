//! What the player wears from Vision's wardrobe (`crates/vision-wardrobe`), here and nowhere
//! else, and what it asks of the Minecraft account.
use super::{Game, remote::OwnProfile, vision_hub};
use horizon_client::{auth, gfx, skins};
use horizon_client_render::render_geometry::Vertex;
use serde_json::Value;
use std::{
    cell::{Cell, RefCell},
    sync::{
        Arc,
        mpsc::{Receiver, TryRecvError, channel},
    },
};
use vision_client::vision_wardrobe::{Account, AccountCape, Ask, WARDROBE, cape::Cape, with};

/// The own cape's texture, whatever its size and frame.
pub(in crate::game) const OWN_CAPE: &str = "vision:cape/own";
const OWNER: Option<&str> = Some("vision");

struct Shown {
    cape: Arc<Cape>,
    frame: usize,
}

type Answer = Result<Value, String>;

thread_local! {
    /// What the texture holds.
    static SHOWN: RefCell<Option<Shown>> = const { RefCell::new(None) };
    /// The part of the texture a cape's sheet is, and whether it has wings that are to be seen.
    static SHEET: Cell<([f32; 4], bool)> = const { Cell::new(([0.0; 4], false)) };
    static ASKED: RefCell<Option<(Ask, Receiver<Answer>)>> = const { RefCell::new(None) };
    /// The skin the wardrobe has as the account's own.
    static OWN_SKIN: RefCell<String> = const { RefCell::new(String::new()) };
}

/// Another account plays now: its skin and capes are asked for anew.
pub(super) fn forget() {
    ASKED.set(None);
    OWN_SKIN.set(String::new());
    with(|w| (w.account, w.own) = (Account::default(), None));
}

/// A picture of its own rather than a part of the atlas: where its vertices get it from.
pub(super) fn from_texture(vertices: &mut [Vertex], handle: u32) {
    let glint_uv = gfx::encode_dynamic_texture_handle(handle);
    for v in vertices {
        v.layer = (v.layer & !0xffff) | gfx::DYNAMIC_OPAQUE_OVERLAY;
        v.glint_uv = glint_uv;
    }
}

impl Game<'_> {
    /// The skin picked in the wardrobe, ready to be drawn, and whether it is slim.
    pub(in crate::game) fn vision_own_skin(&mut self) -> Option<(String, bool)> {
        let worn = with(|w| w.skin_now()).flatten()?;
        let there =
            self.skin_slots.contains(&worn.name) && self.gui.atlas.sprites.contains_key(&worn.name);
        if there {
            self.again_skin(&worn.name);
        } else {
            self.store_skin(worn.name.clone(), worn.px.to_vec());
        }
        Some((worn.name, worn.slim))
    }

    /// The cape picked in the wardrobe, its texture showing the frame it is at.
    pub(in crate::game) fn vision_own_cape(&mut self) -> Option<String> {
        let (cape, frame) = with(|w| w.cape_now()).flatten()?;
        let here = self.dynamic_textures.lookup(OWN_CAPE).is_some();
        let old = SHOWN.with_borrow(|s| {
            s.as_ref()
                .is_some_and(|s| Arc::ptr_eq(&s.cape, &cape) && s.frame == frame)
        });
        SHEET.set((cape.uv(), cape.wings && WARDROBE.get().elytra));
        if !here || !old {
            let id = mod_api::Identifier::parse(OWN_CAPE).ok()?;
            let size = [cape.width, cape.height];
            let pixels = &cape.frames.get(frame)?.rgba;
            let done = if here {
                self.dynamic_textures.update(OWNER, &id, size, pixels)
            } else {
                let atlas = &self.gui.atlas;
                self.dynamic_textures
                    .create(atlas, OWNER, &id, size, pixels)
            };
            if let Err(e) = done {
                log::warn!("Vision: the cape can't be shown: {e:?}");
                return None;
            }
            SHOWN.set(Some(Shown { cape, frame }));
        }
        Some(OWN_CAPE.into())
    }

    /// Where the cape `name` is on its texture, when it is the wardrobe's; `wings` for the
    /// elytra's part of it.
    pub(super) fn vision_cape_sheet(
        &self,
        name: Option<&str>,
        wings: bool,
    ) -> Option<([f32; 4], u32)> {
        if name != Some(OWN_CAPE) {
            return None;
        }
        let (uv, has_wings) = SHEET.get();
        let (handle, _) = self.dynamic_textures.lookup(OWN_CAPE)?;
        (has_wings || !wings).then_some((uv, handle))
    }

    /// Tells the wardrobe about the account and does what it asks of it.
    pub(super) fn vision_wardrobe_frame(&mut self) {
        if vision_hub::with(|v| v.shows_player()) {
            let there = self.auth().is_some();
            with(|w| {
                if w.account.there != there {
                    w.account = Account {
                        there,
                        ..Account::default()
                    };
                }
            });
            self.vision_account_skin();
        }
        let asks = with(|w| w.take_asks()).unwrap_or_default();
        if let Some(ask) = asks.into_iter().next() {
            self.vision_ask_account(ask);
        }
        let answer = ASKED.with_borrow_mut(|asked| {
            let answer = match asked.as_ref()?.1.try_recv() {
                Ok(answer) => answer,
                Err(TryRecvError::Empty) => return None,
                Err(TryRecvError::Disconnected) => Err("The game could not ask.".into()),
            };
            asked.take().map(|(ask, _)| (ask, answer))
        });
        if let Some((ask, answer)) = answer {
            let capes = answer.map(|profile| {
                let textures = skins::services_profile_textures(&profile);
                super::remote::set_title_profile(textures.clone());
                if let Some(remote) = &mut self.remote {
                    remote.own_profile = OwnProfile::Done(Some(textures));
                }
                capes_of(&profile)
            });
            with(|w| w.answered(&ask, capes));
        }
    }

    fn vision_ask_account(&mut self, ask: Ask) {
        let Some(session) = self.auth() else {
            with(|w| w.answered(&ask, Err("Nobody is signed in.".into())));
            return;
        };
        let (give, take) = channel();
        let of = ask.clone();
        let run = move || {
            let answer = match &of {
                Ask::Capes => auth::profile(&session),
                Ask::Skin { png, slim } => auth::change_skin(&session, png, *slim),
                Ask::Cape(id) => auth::change_cape(&session, id.as_deref()),
            };
            _ = give.send(answer);
        };
        _ = std::thread::Builder::new()
            .name("Minecraft account".into())
            .spawn(run);
        ASKED.set(Some((ask, take)));
    }

    /// The skin of the account, for the editor to start from.
    fn vision_account_skin(&mut self) {
        let (uuid, textures) = self.account_textures();
        let found = textures.as_ref().and_then(|textures| {
            let mut downloads = self.skin_downloads.borrow_mut();
            let skin = skins::lookup(textures, false, |kind, url| downloads.state(kind, url));
            Some((skin.flatten()?, textures.slim))
        });
        let default = horizon_client::tab_list::default_skin(uuid);
        let (skin, slim) =
            found.unwrap_or_else(|| (default.to_owned(), default.contains("/slim/")));
        if OWN_SKIN.with_borrow(|own| *own == skin) {
            return;
        }
        if let Some(px) = self.skin_downloads.borrow().any_image(&skin) {
            with(|w| w.own = Some((Arc::new(px), slim)));
            OWN_SKIN.set(skin);
        }
    }
}

fn capes_of(profile: &Value) -> Vec<AccountCape> {
    let text = |cape: &Value, key: &str| cape[key].as_str().map(str::to_owned);
    let capes = profile["capes"].as_array();
    capes
        .into_iter()
        .flatten()
        .filter_map(|cape| {
            Some(AccountCape {
                id: text(cape, "id")?,
                name: text(cape, "alias").unwrap_or_else(|| "Cape".into()),
                url: text(cape, "url")?,
                active: cape["state"] == "ACTIVE",
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_accounts_capes_are_read() {
        let profile = serde_json::json!({ "capes": [
            { "id": "1", "state": "INACTIVE", "url": "http://textures.minecraft.net/texture/a", "alias": "Migrator" },
            { "id": "2", "state": "ACTIVE", "url": "http://textures.minecraft.net/texture/b" },
            { "id": "3" },
        ]});
        let capes = capes_of(&profile);
        let short: Vec<_> = capes.iter().map(|c| (c.name.as_str(), c.active)).collect();
        assert_eq!(short, [("Migrator", false), ("Cape", true)]);
        assert!(capes_of(&Value::Null).is_empty());
    }
}
