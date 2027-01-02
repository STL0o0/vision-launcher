//! Live POV in the game (`crates/vision-pov`): who the player is, what the renderer copies, and
//! the keys and the mouse for the question and the picture.
use super::{Game, vision_hub::with};
use horizon_client::{auth, hud::HudBatch};
use std::time::{Duration, Instant};
use vision_client::vision_pov::{self as pov, draw};
use winit::event::{ElementState, MouseButton, WindowEvent};

/// What shows Vision's server who the player is: the certificate Mojang gives every account for
/// the chat, and a signature with its key. The login itself stays here.
fn badge(session: std::sync::Arc<auth::AuthSession>) -> pov::Badge {
    std::sync::Arc::new(move |nonce| {
        auth::prepare_chat_keys_for(session.clone(), false);
        let end = Instant::now() + Duration::from_secs(10);
        let keys = loop {
            match auth::chat_keys_for(session.uuid) {
                Some(keys) => break keys,
                None if Instant::now() > end => return None,
                None => std::thread::sleep(Duration::from_millis(100)),
            }
        };
        let text = format!("Vision Live POV\n{nonce}");
        let proof = keys.private.sign(horizon_protocol::rsa::SignatureHash::Sha256, text.as_bytes()).ok()?;
        Some(pov::post::badge(session.uuid, keys.public.expires_at, &keys.public.key, &keys.public.signature, nonce, &proof))
    })
}

impl Game<'_> {
    /// A frame begins, in a world or not.
    pub(in crate::game) fn vision_pov_frame(&mut self) {
        if !self.options.is_client_start() || self.options.split_guest {
            return;
        }
        let window = self.renderer.as_ref().map_or([1280, 720], |r| [r.config.width, r.config.height]);
        let told = pov::frame(&pov::Now {
            me: self.auth().map(|session| (session.uuid, badge(session))),
            window,
            playing: self.player.is_some() && self.title.is_none(),
            players: &|| {
                let here = self.remote.as_ref().map(|r| r.tab_players.values());
                here.into_iter().flatten().map(|p| (p.uuid, p.name.clone())).collect()
            },
        });
        for text in told {
            with(|v| v.tell("Live POV", &text));
        }
        let wants = pov::wants();
        let Some(renderer) = &mut self.renderer else { return };
        match (wants, renderer.shares()) {
            (Some((options, out)), now) if now != Some(options) => {
                if let Err(error) = renderer.begin_share(options, out) {
                    pov::stop_sharing();
                    with(|v| v.tell("Live POV", &error.to_string()));
                }
            }
            (None, Some(_)) => renderer.end_share(),
            _ => {}
        }
    }

    pub(super) fn draw_vision_pov(&mut self, batch: &mut HudBatch) {
        if self.title.is_some() {
            self.vision_pov_frame();
        }
        if !draw::moves() {
            return;
        }
        let wide = self.renderer.as_ref().map_or(batch.width, |r| r.config.width as f32);
        let gui = (wide / batch.width.max(1.0)).max(0.1);
        let mouse = (!self.captured).then(|| self.cursor.pixel());
        vision_client::draw_pov(batch, &self.gui.atlas, gui, mouse, with(|v| v.is_open()));
    }

    /// Whether a window event was for Live POV.
    pub(super) fn vision_pov_event(&mut self, event: &WindowEvent) -> bool {
        match event {
            WindowEvent::MouseInput { state, button: MouseButton::Left, .. } if !self.captured => {
                draw::click(self.cursor.pixel(), *state == ElementState::Pressed)
            }
            WindowEvent::CursorMoved { .. } if !self.captured => {
                draw::drag(self.cursor.pixel());
                false
            }
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed && !event.repeat => {
                let winit::keyboard::PhysicalKey::Code(code) = event.physical_key else { return false };
                horizon_client::keybinds::key_name(code).is_some_and(|name| self.vision_pov_key(name))
            }
            _ => false,
        }
    }

    /// A key that is no letter somewhere.
    pub(super) fn vision_pov_key(&mut self, name: &str) -> bool {
        let modifiers = self.modifiers;
        !self.text_field_focused() && with(|v| !v.is_open() && v.pov_key(name, modifiers))
    }
}
