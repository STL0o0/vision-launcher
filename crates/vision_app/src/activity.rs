//! Turns the core's event stream into what the interface shows. A first launch downloads
//! thousands of files, so events are folded here and the interface redraws at most 20 times a
//! second.
use std::collections::HashMap;
use std::time::Duration;

use iced::futures::{Stream, stream};
use vision_events::{
    Event, EventReceiver, GameEvent, GroupedProgressEvent, LaunchStage, Level, Notification,
    ProgressEvent, TaskCategory,
};

#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    pub label: String,
    /// 0 to 1
    pub fraction: f32,
}

#[derive(Debug, Clone, Default)]
pub struct Activity {
    /// Only set when it changed since the last snapshot
    pub stage: Option<(i64, LaunchStage)>,
    /// A game whose window opened, even when more was said after it
    pub opened: Option<i64>,
    pub step: Option<Step>,
    pub error: Option<String>,
}

struct Child {
    category: TaskCategory,
    label: String,
    current: u64,
    total: u64,
}

#[derive(Default)]
struct Tracker {
    children: HashMap<uuid::Uuid, Child>,
    expected: HashMap<TaskCategory, u64>,
    latest: Option<uuid::Uuid>,
}

impl Tracker {
    fn progress(&mut self, event: GroupedProgressEvent) {
        match event {
            GroupedProgressEvent::Start { .. }
            | GroupedProgressEvent::End { .. }
            | GroupedProgressEvent::Abort { .. } => *self = Self::default(),
            GroupedProgressEvent::Expect {
                category, total, ..
            } => *self.expected.entry(category).or_default() += total,
            GroupedProgressEvent::AddChild {
                child_id,
                label,
                total,
                category,
                ..
            } => {
                let child = Child {
                    category,
                    label,
                    current: 0,
                    total,
                };
                self.children.insert(child_id, child);
                self.latest = Some(child_id);
            }
            GroupedProgressEvent::UpdateChild {
                child_id,
                current,
                total,
                ..
            } => {
                if let Some(child) = self.children.get_mut(&child_id) {
                    child.current = current;
                    child.total = total;
                    self.latest = Some(child_id);
                }
            }
            GroupedProgressEvent::FinishChild { child_id, .. } => {
                if let Some(child) = self.children.get_mut(&child_id) {
                    child.current = child.total;
                }
            }
            GroupedProgressEvent::SetChildPhase { .. } => {}
        }
    }

    /// A category announced up front (thousands of assets) is one bar; anything else is its own
    fn step(&self) -> Option<Step> {
        let latest = self.children.get(&self.latest?)?;
        let (label, current, total) = match self.expected.get(&latest.category) {
            Some(expected) => {
                let same = || {
                    self.children
                        .values()
                        .filter(|child| child.category == latest.category)
                };
                let total: u64 = same().map(|child| child.total).sum();
                (
                    format!("Downloading {}", latest.category.label().to_lowercase()),
                    same().map(|child| child.current).sum(),
                    total.max(*expected),
                )
            }
            None => (latest.label.clone(), latest.current, latest.total),
        };
        Some(Step {
            label,
            fraction: (current as f32 / total.max(1) as f32).clamp(0.0, 1.0),
        })
    }

    fn apply(&mut self, event: Event, out: &mut Activity) {
        match event {
            Event::Progress(ProgressEvent::Grouped(event)) => self.progress(event),
            Event::Game(GameEvent::Stage { cluster_id, stage }) => {
                out.stage = Some((cluster_id, stage));
                if stage == LaunchStage::Running {
                    out.opened = Some(cluster_id);
                }
            }
            Event::Notification(Notification::Message(message)) => {
                if message.level == Level::Error {
                    out.error = Some(format!("{}. {}", message.title, message.body));
                } else {
                    tracing::info!(title = %message.title, body = %message.body, "notice");
                }
            }
            // The core only asks when files failed to download. Unanswered means "don't launch"
            Event::Notification(Notification::Prompt(prompt)) => drop(prompt),
            _ => {}
        }
    }
}

pub fn watch(receiver: EventReceiver) -> impl Stream<Item = Activity> {
    stream::unfold(
        (receiver, Tracker::default()),
        |(mut receiver, mut tracker)| async move {
            let first = receiver.recv().await?;
            let mut out = Activity::default();
            tracker.apply(first, &mut out);
            tokio::time::sleep(Duration::from_millis(50)).await;
            while let Ok(event) = receiver.try_recv() {
                tracker.apply(event, &mut out);
            }
            out.step = tracker.step();
            Some((out, (receiver, tracker)))
        },
    )
}

#[cfg(test)]
mod tests {
    use vision_events::{EventBus, GroupedProgressSession};

    use super::*;

    fn drain(tracker: &mut Tracker, receiver: &mut EventReceiver) -> Activity {
        let mut out = Activity::default();
        while let Ok(event) = receiver.try_recv() {
            tracker.apply(event, &mut out);
        }
        out.step = tracker.step();
        out
    }

    #[test]
    fn announced_files_share_one_bar_and_a_later_step_starts_over() {
        let (bus, mut receiver) = EventBus::channel();
        let mut tracker = Tracker::default();
        let session = GroupedProgressSession::start(&bus, "x");
        session.expect(TaskCategory::Assets, 2, 200);
        let asset = session.child("a.ogg", 100, TaskCategory::Assets);
        asset.finish();
        let step = drain(&mut tracker, &mut receiver).step.unwrap();
        assert_eq!(step.label, "Downloading assets");
        assert!((step.fraction - 0.5).abs() < 0.001);

        let prepare = session.child("Preparing Vision", 1000, TaskCategory::Packages);
        prepare.set_progress(250, Some(1000));
        let step = drain(&mut tracker, &mut receiver).step.unwrap();
        assert_eq!(step.label, "Preparing Vision");
        assert!((step.fraction - 0.25).abs() < 0.001);

        prepare.finish();
        session.finish();
        assert_eq!(drain(&mut tracker, &mut receiver).step, None);
    }
}
