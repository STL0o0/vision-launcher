//! Asks once more before the player leaves. Written from the README of Polyfrost's
//! ConfirmDisconnect.
use vision_config::{Category, Opt, settings};

settings! {
    pub struct ConfirmDisconnect in CONFIRM_DISCONNECT = ("confirm_disconnect", "Confirm Disconnect",
        "Asks once more before you leave, so that a wrong click doesn't throw you out of a server.",
        Category::Server, "enabled", icon = "alert-circle") {
        enabled: bool = true => Opt::switch("Enabled"),
        servers: bool = true => Opt::switch("On servers and Realms").needs("enabled"),
        worlds: bool = false => Opt::switch("In my own worlds").needs("enabled"),
    }
}

pub fn asks(own_world: bool) -> bool {
    let set = CONFIRM_DISCONNECT.get();
    set.enabled && if own_world { set.worlds } else { set.servers }
}
