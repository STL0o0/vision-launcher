//! The switch and the way into the voice chat, which is Horizon Voice Chat (`extras/mods/voicechat`),
//! and what it has to be told and says.
use std::sync::{
    Mutex,
    atomic::{AtomicBool, Ordering::Relaxed},
};
use vision_config::{Category, Opt, settings};

settings! {
    pub struct VoiceChat in VOICE_CHAT = ("voice_chat", "Voice Chat",
        "Talk with players near you on servers that have Simple Voice Chat. Horizon Voice Chat by Nirokx and Zeropainter2386.",
        Category::Chat, "enabled", icon = "volume") {
        enabled: bool = false => Opt::switch("Enabled")
            .about("Your microphone is only used on a server that has voice chat.").keywords(&["microphone", "push to talk", "mute", "simple voice chat"]),
        open: () = () => Opt::button("Voice chat menu", "Open")
            .about("Also in the pause menu, or press V. Push to talk is Caps Lock, J mutes you; change the keys in Options, Controls.").needs("enabled"),
    }
}

/// The start of the names of its messages.
const CHANNEL: &str = "voicechat:";
/// More than this many wait for nobody.
const MOST: usize = 512;

static WANTED: AtomicBool = AtomicBool::new(false);
static HEARD: Mutex<Vec<(String, Vec<u8>)>> = Mutex::new(Vec::new());
static STATUS: Mutex<String> = Mutex::new(String::new());

/// Opens its menu in the next frame.
pub fn want() {
    WANTED.store(true, Relaxed);
}

/// Whether that was asked for since this was last called.
pub fn wanted() -> bool {
    WANTED.load(Relaxed) && WANTED.swap(false, Relaxed)
}

/// A message from the server. Only the voice chat's are kept, and only while it is on.
pub fn heard(channel: &str, data: &[u8]) {
    if !channel.starts_with(CHANNEL) || !VOICE_CHAT.get().enabled {
        return;
    }
    let mut heard = HEARD.lock().unwrap_or_else(|e| e.into_inner());
    if heard.len() < MOST {
        heard.push((channel.to_owned(), data.to_vec()));
    }
}

/// The messages since this was last called, in order.
pub fn take() -> Vec<(String, Vec<u8>)> {
    std::mem::take(&mut *HEARD.lock().unwrap_or_else(|e| e.into_inner()))
}

/// How it is, for the pause menu.
pub fn tell(status: &str) {
    let mut now = STATUS.lock().unwrap_or_else(|e| e.into_inner());
    if *now != status {
        status.clone_into(&mut now);
    }
}

pub fn status() -> String {
    STATUS.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_hears_only_its_own_messages_and_only_while_it_is_on() {
        heard("voicechat:secret", &[1]);
        assert!(take().is_empty(), "it is off at first");
        VOICE_CHAT.change(|v| v.enabled = true);
        heard("minecraft:brand", &[2]);
        heard("voicechat:secret", &[3]);
        heard("voicechat:state", &[4]);
        let names: Vec<_> = take().into_iter().map(|(channel, data)| (channel, data[0])).collect();
        assert_eq!(names, [("voicechat:secret".to_owned(), 3), ("voicechat:state".to_owned(), 4)]);
        assert!(take().is_empty());
        for _ in 0..2 * MOST {
            heard("voicechat:state", &[]);
        }
        assert_eq!(take().len(), MOST);
        VOICE_CHAT.change(|v| v.enabled = false);
        want();
        assert!(wanted() && !wanted());
    }
}
