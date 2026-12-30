//! Windows' volume mixer: every program has a session on each device it plays on, with a meter.
use std::time::{Duration, Instant};
use windows::{
    Win32::{
        Media::Audio::{
            AudioSessionStateActive, DEVICE_STATE_ACTIVE, Endpoints::IAudioMeterInformation,
            IAudioSessionControl2, IAudioSessionManager2, IMMDeviceEnumerator, ISimpleAudioVolume,
            MMDeviceEnumerator, eRender,
        },
        System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx},
    },
    core::{Interface, Result},
};

/// Quieter than this is a program that keeps its line open and says nothing (-60 dB).
const HEARD: f32 = 0.001;
/// How often new programs and devices are looked for; the meters are read each time.
const LOOK: Duration = Duration::from_secs(2);

struct Session {
    control: IAudioSessionControl2,
    meter: IAudioMeterInformation,
    volume: ISimpleAudioVolume,
}

#[derive(Default)]
pub(crate) struct Ears {
    sessions: Vec<Session>,
    looked: Option<Instant>,
    failed: bool,
}

impl Ears {
    /// Whether another program makes a sound right now.
    pub fn hear(&mut self) -> bool {
        if self.looked.is_none_or(|at| at.elapsed() >= LOOK) {
            self.looked = Some(Instant::now());
            match others() {
                Ok(sessions) => self.sessions = sessions,
                Err(e) => {
                    self.sessions.clear();
                    if !std::mem::replace(&mut self.failed, true) {
                        log::warn!("the volume mixer doesn't answer: {e}");
                    }
                }
            }
        }
        self.sessions.iter().any(|s| s.heard().unwrap_or(false))
    }
}

impl Session {
    fn heard(&self) -> Result<bool> {
        // SAFETY: plain calls on interfaces this thread made and holds.
        unsafe {
            Ok(self.control.GetState()? == AudioSessionStateActive
                && !self.volume.GetMute()?.as_bool()
                && self.meter.GetPeakValue()? * self.volume.GetMasterVolume()? > HEARD)
        }
    }
}

/// The sessions of every other program on every device.
fn others() -> Result<Vec<Session>> {
    let own = std::process::id();
    let mut found = Vec::new();
    // SAFETY: COM is initialised on this thread, which is ours and stays; every interface is
    // counted by its wrapper and used on this thread alone.
    unsafe {
        // Again on each look: it only says that it already is.
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let devices: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let devices = devices.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
        for index in 0..devices.GetCount()? {
            // One that is being unplugged fails alone.
            let Ok(sessions) = devices
                .Item(index)
                .and_then(|device| device.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None))
                .and_then(|manager| manager.GetSessionEnumerator())
            else {
                continue;
            };
            for index in 0..sessions.GetCount()? {
                let Ok(control) = sessions.GetSession(index) else {
                    continue;
                };
                let Ok(control) = control.cast::<IAudioSessionControl2>() else {
                    continue;
                };
                if control.GetProcessId().is_ok_and(|id| id == own) {
                    continue;
                }
                if let (Ok(meter), Ok(volume)) = (control.cast(), control.cast()) {
                    found.push(Session { control, meter, volume });
                }
            }
        }
    }
    Ok(found)
}
