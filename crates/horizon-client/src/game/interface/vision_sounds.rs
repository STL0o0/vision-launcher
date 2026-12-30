//! What Vision's Sound Volumes (`vision_mods::sounds`) needs of the game: the volumes in use, the
//! names of its sounds, and one played to hear it.
use super::{Game, Screen};
use horizon_client::text::Text;
use vision_client::mods::sounds;

impl Game<'_> {
    pub(in crate::game) fn vision_sounds_frame(&mut self) {
        self.audio.set_own_volumes(sounds::own());
        self.audio.set_hush(vision_client::music_level());
        if sounds::asked() {
            let list = self.audio.events_said();
            sounds::tell(list.into_iter().map(|(id, subtitle)| {
                let said = subtitle.map(|key| Text::translate(&key, &[]).plain());
                (id, said.filter(|text| !text.is_empty()))
            }));
        }
        let next = sounds::take_preview();
        // Leaving the menu ends it, as another one does.
        if (next.is_some() || self.screen != Screen::Vision && self.title.is_none())
            && let Some(id) = self.sound_preview.take()
        {
            self.audio.stop_mod_sound(id);
        }
        if let Some(event) = next {
            self.sound_preview = Some(self.audio.play_preview(&event));
        }
    }
}
