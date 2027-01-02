//! The games that were started, also by a launcher that is closed by now. Each has a note and a
//! log of its own, so that the console finds them again and Play knows what is running.
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
use vision_common::paths;

use crate::{EngineResult, java_store::write_json};

/// This many are kept, the newest first
const KEPT: usize = 15;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Session {
    /// When it was started, in milliseconds: no two have the same
    pub id: i64,
    /// What was played: "Vision, newest" or a build of Horizon
    pub profile: String,
    pub pid: u32,
    /// The program's path, to tell it from another one that got its number later
    pub program: PathBuf,
    /// The window is open
    #[serde(default)]
    pub ready: bool,
    #[serde(default)]
    pub ended: bool,
    #[serde(default)]
    pub error: Option<String>,
}

fn folder() -> EngineResult<PathBuf> {
    let folder = paths::logs_dir()?.join("games");
    std::fs::create_dir_all(&folder)?;
    Ok(folder)
}

/// A number for a new session
pub fn fresh() -> i64 {
    static LAST: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(0);
    use std::sync::atomic::Ordering::Relaxed;
    let now = chrono::Utc::now().timestamp_millis();
    LAST.fetch_max(now - 1, Relaxed);
    LAST.fetch_add(1, Relaxed) + 1
}

pub fn log_of(id: i64) -> EngineResult<PathBuf> {
    Ok(folder()?.join(format!("{id}.log")))
}

/// The game makes this file once its window shows something
pub fn ready_of(id: i64) -> EngineResult<PathBuf> {
    Ok(folder()?.join(format!("{id}.ready")))
}

impl Session {
    pub fn save(&self) -> EngineResult<()> {
        Ok(write_json(&folder()?.join(format!("{}.json", self.id)), self)?)
    }

    /// Whether `system` has its process
    fn is_in(&self, system: &System) -> bool {
        !self.ended
            && system.process(Pid::from_u32(self.pid)).is_some_and(|process| {
                process.exe().is_none_or(|exe| same(exe, &self.program))
            })
    }
}

fn same(a: &Path, b: &Path) -> bool {
    a == b || a.file_name().is_some() && a.file_name() == b.file_name()
}

/// Every game that is remembered, the newest first. Older ones and their logs are deleted
pub fn all() -> Vec<Session> {
    folder().map(|folder| all_in(&folder)).unwrap_or_default()
}

fn all_in(folder: &Path) -> Vec<Session> {
    let files = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|file| file.path());
    let mut all: Vec<Session> = files
        .filter(|path| path.extension().is_some_and(|kind| kind == "json"))
        .filter_map(|path| serde_json::from_slice(&std::fs::read(path).ok()?).ok())
        .collect();
    all.sort_by_key(|session| std::cmp::Reverse(session.id));
    for old in all.drain(KEPT.min(all.len())..) {
        for kind in ["json", "log", "ready"] {
            let _ = std::fs::remove_file(folder.join(format!("{}.{kind}", old.id)));
        }
    }
    all
}

/// The games among `sessions` that are open
pub fn open(sessions: &[Session]) -> Vec<Session> {
    if sessions.iter().all(|session| session.ended) {
        return Vec::new();
    }
    let mut pids: Vec<Pid> = sessions.iter().map(|session| Pid::from_u32(session.pid)).collect();
    // Asked for twice, a process is not found
    pids.sort_unstable();
    pids.dedup();
    let mut system = System::new();
    let what = ProcessRefreshKind::nothing().with_exe(UpdateKind::Always);
    system.refresh_processes_specifics(ProcessesToUpdate::Some(&pids), true, what);
    sessions.iter().filter(|session| session.is_in(&system)).cloned().collect()
}

/// Brings the window of a game to the front. False where the system has no way to
pub fn focus(pid: u32) -> bool {
    #[cfg(windows)]
    return windows::focus(pid);
    #[cfg(not(windows))]
    {
        let id = pid.to_string();
        // On X11 and where these are installed
        [("xdotool", vec!["search", "--pid", &id, "windowactivate"])]
            .iter()
            .any(|(program, args)| {
                std::process::Command::new(program).args(args).output().is_ok_and(|out| out.status.success())
            })
    }
}

#[cfg(windows)]
mod windows {
    use windows_sys::Win32::Foundation::{HWND, LPARAM};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowThreadProcessId, IsIconic, IsWindowVisible, SW_RESTORE,
        SetForegroundWindow, ShowWindow,
    };

    struct Find {
        pid: u32,
        window: HWND,
    }

    unsafe extern "system" fn look(window: HWND, find: LPARAM) -> i32 {
        // SAFETY: `focus` passes its own `Find`, which outlives the search
        let find = unsafe { &mut *(find as *mut Find) };
        let mut pid = 0;
        // SAFETY: the window is the one Windows is going through
        let shown = unsafe {
            GetWindowThreadProcessId(window, &mut pid);
            IsWindowVisible(window) != 0
        };
        if shown && pid == find.pid {
            find.window = window;
            return 0;
        }
        1
    }

    pub fn focus(pid: u32) -> bool {
        let mut find = Find { pid, window: std::ptr::null_mut() };
        // SAFETY: `look` only uses `find` during this call
        unsafe {
            EnumWindows(Some(look), &raw mut find as LPARAM);
            if find.window.is_null() {
                return false;
            }
            if IsIconic(find.window) != 0 {
                ShowWindow(find.window, SW_RESTORE);
            }
            SetForegroundWindow(find.window) != 0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session(id: i64, pid: u32, program: &Path) -> Session {
        Session {
            id,
            profile: "Vision, newest".to_owned(),
            pid,
            program: program.to_owned(),
            ready: true,
            ended: false,
            error: None,
        }
    }

    #[test]
    fn only_games_that_run_count() {
        let me = std::env::current_exe().unwrap();
        let mine = session(1, std::process::id(), &me);
        let other = session(2, std::process::id(), Path::new("/somewhere/horizon-client"));
        let gone = session(3, u32::MAX - 1, &me);
        let ended = Session { ended: true, ..mine.clone() };
        assert_eq!(open(&[mine.clone(), other, gone, ended]), [mine]);
    }

    #[test]
    fn the_newest_are_kept_and_no_two_are_the_same() {
        assert!(fresh() < fresh());
        let dir = std::env::temp_dir().join(format!("vision-sessions-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for id in 0..20 {
            let note = session(id, 1, Path::new("game"));
            write_json(&dir.join(format!("{id}.json")), &note).unwrap();
            std::fs::write(dir.join(format!("{id}.log")), "x").unwrap();
        }
        let all = all_in(&dir);
        assert_eq!((all.len(), all[0].id), (KEPT, 19));
        assert!(!dir.join("0.log").exists() && dir.join("19.log").exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
