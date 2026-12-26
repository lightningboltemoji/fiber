//! The window's downloads: what they say in the capsule under the panel, and in the list it opens
//! into.

use rune::{Drag, Phase, Pixels};

use super::{Event, Tabs, drag::THRESHOLD};

/// How long the capsule shows that the last download finished.
const FINISHED_TIME: f64 = 1.8;
/// The most files whose icons the capsule fans out.
pub const MAX_FANNED: usize = 3;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Status {
    /// Or paused.
    #[default]
    InProgress,
    /// Held until the user keeps it or deletes it, as it may be harmful.
    NeedsReview,
    Complete,
    Failed,
    Cancelled,
}

#[derive(Clone, Debug, Default)]
pub struct Download {
    pub id: String,
    /// Its file's.
    pub name: String,
    pub status: Status,
    /// What Chrome says of one that failed or was cancelled.
    pub status_text: String,
    /// Why it needs review.
    pub warning: String,
    /// The site it's from, or empty.
    pub origin: String,
    pub received: u64,
    /// None while it isn't known.
    pub total: Option<u64>,
    pub seconds_left: Option<f64>,
    pub paused: bool,
    pub can_resume: bool,
    pub can_retry: bool,
    pub can_keep: bool,
    /// It finished, but its file has gone since.
    pub missing: bool,
    /// The file's own, if the desktop has one.
    pub icon: Option<Pixels>,
}

/// What the user does with one of them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    Open,
    /// Out of the list, as its file.
    DragOut,
    ShowInFolder,
    Pause,
    Resume,
    Cancel,
    Retry,
    Keep,
    Delete,
    /// Takes it off the list. Its file stays.
    Remove,
}

impl Download {
    pub fn is_active(&self) -> bool {
        matches!(self.status, Status::InProgress | Status::NeedsReview)
    }

    pub fn can_open(&self) -> bool {
        self.status == Status::Complete && !self.missing
    }

    /// Whether there's no file to open, and won't be.
    pub fn is_dim(&self) -> bool {
        !self.is_active() && !self.can_open()
    }

    /// From 0 to 1, or none while its size isn't known.
    pub fn progress(&self) -> Option<f32> {
        let total = self.total.filter(|total| *total > 0)?;
        Some((self.received as f64 / total as f64).min(1.) as f32)
    }

    /// The line under its name: how far along it is, or where it came from.
    pub fn subtitle(&self) -> String {
        let amount = || match self.total {
            Some(total) => format!("{} of {}", bytes(self.received), bytes(total)),
            None => bytes(self.received),
        };
        let join = |parts: [Option<String>; 2]| {
            let parts = parts.into_iter().flatten().filter(|part| !part.is_empty());
            parts.collect::<Vec<_>>().join(" · ")
        };
        match self.status {
            Status::InProgress if self.paused => join([Some("Paused".into()), Some(amount())]),
            Status::InProgress => join([Some(amount()), self.seconds_left.map(time_left)]),
            Status::NeedsReview => "May be harmful".into(),
            Status::Complete if self.missing => "Deleted".into(),
            Status::Complete => {
                let size = self.total.unwrap_or(0).max(self.received);
                join([Some(bytes(size)), Some(self.origin.clone())])
            }
            Status::Failed | Status::Cancelled => self.status_text.clone(),
        }
    }

    /// Picking up where it left off, or starting again.
    pub fn retry(&self) -> Option<(&'static str, Action)> {
        let resume = self.can_resume.then_some(("Resume", Action::Resume));
        resume.or(self.can_retry.then_some(("Retry", Action::Retry)))
    }

    /// Everything there is to do with it, by the menu's names, and what's most of it by its row.
    pub fn actions(&self) -> Vec<(&'static str, Action)> {
        let remove = ("Remove from list", Action::Remove);
        match self.status {
            Status::InProgress => {
                let (label, action) =
                    if self.paused { ("Resume", Action::Resume) } else { ("Pause", Action::Pause) };
                vec![(label, action), ("Cancel", Action::Cancel)]
            }
            Status::NeedsReview => {
                let keep = self.can_keep.then_some(("Keep", Action::Keep));
                [("Delete", Action::Delete)].into_iter().chain(keep).collect()
            }
            Status::Complete if self.missing => vec![remove],
            Status::Complete => {
                let show =
                    if cfg!(target_os = "macos") { "Show in Finder" } else { "Show in folder" };
                vec![("Open", Action::Open), (show, Action::ShowInFolder), remove]
            }
            Status::Failed | Status::Cancelled => {
                self.retry().into_iter().chain([remove]).collect()
            }
        }
    }
}

/// As a file's size is told: "345 KB", "12.3 MB".
fn bytes(count: u64) -> String {
    const UNITS: [(&str, f64, usize); 4] =
        [("TB", 1e12, 2), ("GB", 1e9, 2), ("MB", 1e6, 1), ("KB", 1e3, 0)];
    let count = count as f64;
    // By what it rounds to, so that there's no "1000 KB".
    let fits = |&&(_, size, digits): &&(&str, f64, usize)| {
        count / size + 0.5 / 10f64.powi(digits as i32) >= 1.
    };
    let Some(&(unit, size, digits)) = UNITS.iter().find(fits) else {
        return format!("{count} bytes");
    };
    let number = format!("{:.digits$}", count / size);
    let number =
        if digits > 0 { number.trim_end_matches('0').trim_end_matches('.') } else { &number };
    format!("{number} {unit}")
}

fn time_left(seconds: f64) -> String {
    let (count, unit) = match seconds.ceil().max(1.) {
        seconds if seconds >= 3600. => ((seconds / 3600.).round(), "hr"),
        seconds if seconds >= 60. => ((seconds / 60.).round(), "min"),
        seconds => (seconds, "sec"),
    };
    format!("{count} {unit} left")
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Indicator {
    /// How far along those in progress are together, or none while no size is known.
    Progress(Option<f32>),
    Paused(Option<f32>),
    Review,
    /// The last one just finished.
    Finished,
    /// The icons of the newest files, and how many.
    Files(usize),
}

/// What the capsule says.
#[derive(Clone, Debug, PartialEq)]
pub struct Summary {
    pub title: String,
    pub indicator: Indicator,
}

impl Tabs {
    pub fn set_downloads(&mut self, downloads: Vec<Download>) {
        let was_active = |id: &str| {
            self.downloads.iter().any(|old| old.id == id && old.status == Status::InProgress)
        };
        let finished = |new: &Download| new.status == Status::Complete && was_active(&new.id);
        let all_done = downloads.iter().all(|download| !download.is_active());
        if self.open && all_done && downloads.iter().any(finished) {
            self.finished_until = Some(self.now + FINISHED_TIME);
        }
        self.settled = self.open;
        self.downloads_open &= !downloads.is_empty();
        self.downloads = downloads;
    }

    /// None with no downloads.
    pub fn downloads_summary(&self) -> Option<Summary> {
        let of = |status| self.downloads.iter().filter(move |it| it.status == status);
        let all = self.downloads.len();
        let (review, active) = (of(Status::NeedsReview).count(), of(Status::InProgress).count());
        let (title, indicator) = match (review, active, all) {
            (_, _, 0) => return None,
            (1, ..) => ("Review download".into(), Indicator::Review),
            (2.., ..) => (format!("Review {review} downloads"), Indicator::Review),
            (_, 1.., _) if of(Status::InProgress).all(|download| download.paused) => {
                (format!("{active} paused"), Indicator::Paused(self.downloads_progress()))
            }
            (_, 1.., _) => {
                (format!("{active} in progress"), Indicator::Progress(self.downloads_progress()))
            }
            _ => {
                let title = if all == 1 { "1 download".into() } else { format!("{all} downloads") };
                (
                    title,
                    match self.finished_until {
                        Some(_) => Indicator::Finished,
                        None => Indicator::Files(all.min(MAX_FANNED)),
                    },
                )
            }
        };
        Some(Summary { title, indicator })
    }

    /// How much is in of all those in progress whose size is known.
    fn downloads_progress(&self) -> Option<f32> {
        let sized = self.downloads.iter().filter(|it| it.status == Status::InProgress);
        let sized =
            sized.filter_map(|it| Some((it.received, it.total.filter(|total| *total > 0)?)));
        let (received, total) =
            sized.fold((0, 0), |(received, total), it| (received + it.0.min(it.1), total + it.1));
        (total > 0).then(|| (received as f64 / total as f64) as f32)
    }

    pub fn show_downloads(&mut self, open: bool) {
        self.downloads_open = open && !self.downloads.is_empty();
        self.hovered_download = None;
    }

    pub fn hover_download(&mut self, id: &str, on: bool) {
        if on {
            self.hovered_download = Some(id.into());
        } else if self.hovered_download.as_deref() == Some(id) {
            self.hovered_download = None;
        }
    }

    /// A press on a finished one, which opens it unless the pointer takes it somewhere.
    pub fn pull_download(&mut self, id: &str, drag: &Drag) {
        let moved = drag.dx.hypot(drag.dy) >= THRESHOLD;
        match drag.phase {
            Phase::Down => self.is_dragging_out = false,
            Phase::Move if moved && !self.is_dragging_out => {
                self.is_dragging_out = true;
                self.act_on_download(id, Action::DragOut);
            }
            Phase::Up if !self.is_dragging_out && !drag.cancelled() => {
                self.act_on_download(id, Action::Open);
            }
            _ => {}
        }
    }

    pub fn act_on_download(&mut self, id: &str, action: Action) {
        self.events.push_back(Event::Download(id.into(), action));
    }
}
