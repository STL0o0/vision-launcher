//! An export: every clip of the project rendered to a part, then the parts joined into a video.
use crate::{
    export::{ExportSettings, export_frames, part_settings},
    ffmpeg,
    settings::Replay,
    timeline::{Clip, Project, TICKS_PER_SECOND, cropped, overlap, total},
};
use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::mpsc,
    thread,
};

pub struct Job {
    project: Project,
    settings: ExportSettings,
    stem: String,
    parts: PathBuf,
    next: usize,
}

/// One clip to render.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub index: usize,
    pub clip: Clip,
    pub settings: ExportSettings,
    /// The video of it goes here.
    pub file: PathBuf,
}

impl Job {
    /// `root` is Vision's folder, `name` the project's. `free` says how many bytes a folder's
    /// disk has left.
    pub fn new(
        full: &Project,
        replay: &Replay,
        root: &Path,
        name: &str,
        free: impl Fn(&Path) -> Option<u64>,
    ) -> Result<Self, String> {
        let project = cropped(full);
        if project.clips.is_empty() {
            return Err("The export range is too short to render".into());
        }
        let seconds = f64::from(total(&project.clips)) / f64::from(TICKS_PER_SECOND);
        let settings = replay.export_settings(root);
        let settings = settings.sized_to(replay.size.megabytes(), seconds);
        let (needed, free) = (settings.rough_bytes(seconds), free(&settings.output));
        if let Some(free) = free.filter(|f| *f < needed) {
            return Err(format!(
                "Not enough disk space: this video needs about {} MB and only {} MB is free. Free some up or pick another output folder",
                needed >> 20,
                free >> 20
            ));
        }
        Ok(Self {
            parts: settings.output.join(format!(".{name}-parts")),
            stem: name.into(),
            project,
            settings,
            next: 0,
        })
    }
    pub fn clips(&self) -> &[Clip] {
        &self.project.clips
    }
    pub fn settings(&self) -> &ExportSettings {
        &self.settings
    }
    fn part_file(&self, index: usize) -> PathBuf {
        let extension = self.settings.container.extension();
        self.parts.join(format!("{index}.{extension}"))
    }
    /// The next clip to render, or none when they all are.
    pub fn next_part(&mut self) -> io::Result<Option<Part>> {
        let index = self.next;
        let Some(clip) = self.clips().get(index).cloned() else {
            return Ok(None);
        };
        fs::create_dir_all(&self.parts)?;
        self.next += 1;
        Ok(Some(Part {
            index,
            clip,
            settings: part_settings(&self.project, &self.settings, index),
            file: self.part_file(index),
        }))
    }
    /// Throws the parts away.
    pub fn abandon(self) {
        self.clean();
    }
    fn clean(&self) {
        if self.parts.exists()
            && let Err(e) = fs::remove_dir_all(&self.parts)
        {
            log::warn!("Vision: {} can't be deleted: {e}", self.parts.display());
        }
    }
    /// Joins the parts on a thread; answers the video, or what went wrong.
    pub fn join(self, ffmpeg: PathBuf) -> mpsc::Receiver<Result<PathBuf, String>> {
        let (send, receive) = mpsc::channel();
        let work = move || {
            let joined = self.join_parts(&ffmpeg);
            let result = match joined {
                Ok(output) => {
                    self.clean();
                    Ok(output)
                }
                Err(e) => {
                    log::warn!("Vision: the parts of a video can't be joined: {e}");
                    let e = e.to_string();
                    let last = e.lines().last().unwrap_or_default();
                    let last: String = last.chars().take(200).collect();
                    let parts = self.parts.display();
                    Err(format!(
                        "Could not join the parts: {last}. They are in {parts}"
                    ))
                }
            };
            let _ = send.send(result);
        };
        let started = thread::Builder::new()
            .name("vision-replay-join".into())
            .spawn(work);
        if let Err(e) = started {
            log::warn!("Vision: a video can't be joined: {e}");
        }
        receive
    }
    fn output(&self) -> PathBuf {
        let extension = self.settings.container.extension();
        let name = |n: u32| match n {
            1 => format!("{}.{extension}", self.stem),
            n => format!("{} {n}.{extension}", self.stem),
        };
        let paths = (1..).map(|n| self.settings.output.join(name(n)));
        paths.into_iter().find(|p| !p.exists()).unwrap_or_default()
    }
    fn join_parts(&self, ffmpeg: &Path) -> io::Result<PathBuf> {
        let files: Vec<PathBuf> = (0..self.next).map(|i| self.part_file(i)).collect();
        let output = self.output();
        if let [only] = files.as_slice() {
            fs::rename(only, &output)?;
            return Ok(output);
        }
        let clips = self.clips();
        let joined = self.parts.join("joined.tmp");
        let seconds = |ticks: i32| f64::from(ticks) / f64::from(TICKS_PER_SECOND);
        let crossfades: Vec<f64> = (0..clips.len())
            .map(|i| seconds(overlap(clips, i)))
            .collect();
        let args = if crossfades.iter().any(|c| *c > 0.0) {
            let settings = self.settings.clone().with_best_encoder(ffmpeg);
            let fps = settings.fps;
            let long =
                |c: &Clip| f64::from(export_frames(c.length(), fps, c.speed)) / f64::from(fps);
            let durations: Vec<f64> = clips.iter().map(long).collect();
            let graph = ffmpeg::transition_graph(&durations, &crossfades, &settings);
            ffmpeg::transition_args(&settings, &files, &graph, &joined)
        } else {
            let list = self.parts.join("parts.txt");
            fs::write(&list, ffmpeg::concat_list(&files))?;
            ffmpeg::concat_args(&self.settings, &list, &joined)
        };
        let done = ffmpeg::command(ffmpeg, &args).output()?;
        if !done.status.success() {
            let said = String::from_utf8_lossy(&done.stderr);
            let said = said.trim();
            return Err(io::Error::other(if said.is_empty() {
                format!("ffmpeg stopped with {}", done.status)
            } else {
                said.to_owned()
            }));
        }
        fs::rename(&joined, &output)?;
        Ok(output)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn project() -> Project {
        Project {
            clips: vec![Clip::new("a", 0, 20), Clip::new("b", 0, 20)],
            ..Project::default()
        }
    }

    #[test]
    fn an_export_needs_room() {
        let (root, replay) = (Path::new("root"), Replay::default());
        let job = |free| Job::new(&project(), &replay, root, "x", |_| free);
        assert!(job(Some(10)).is_err_and(|e| e.contains("disk space")));
        assert!(job(None).is_ok());
        let none = Job::new(&Project::default(), &replay, root, "x", |_| None);
        assert!(none.is_err());
    }

    #[test]
    fn a_video_never_replaces_another() {
        let root = TempDir::new().unwrap();
        let one = Project {
            clips: vec![Clip::new("a", 0, 20)],
            ..Project::default()
        };
        for name in ["x.mp4", "x 2.mp4"] {
            let job = Job::new(&one, &Replay::default(), root.path(), "x", |_| None);
            let mut job = job.unwrap();
            let part = job.next_part().unwrap().unwrap();
            assert_eq!(part.settings.part, None);
            fs::write(&part.file, "video").unwrap();
            assert_eq!(job.next_part().unwrap(), None);
            let parts = job.parts.clone();
            let output = job.join("no ffmpeg needed".into()).recv().unwrap().unwrap();
            assert_eq!(output.file_name().unwrap(), name);
            assert!(!parts.exists());
        }
    }
}
