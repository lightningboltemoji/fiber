//! What a profile's palettes search: the tabs of all its windows, the text of their pages, and the
//! windows it can bring back.

use std::{
    cell::RefCell,
    collections::HashSet,
    rc::Rc,
    sync::{
        Arc,
        mpsc::{Receiver, Sender, channel},
    },
    thread,
};

use super::{
    pages::{PageMatch, Pages},
    search::{Candidate, PageCandidate, Query},
};
use crate::tabs::Tab;

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    ClosedWindow,
    EarlierSession,
}

impl Kind {
    /// What finds one, besides its pages.
    fn aliases(self) -> [&'static str; 3] {
        match self {
            Self::ClosedWindow => ["Closed Window", "Reopen Window", "Recently Closed"],
            Self::EarlierSession => ["Previous Session", "Reopen Session", "Restore Session"],
        }
    }
}

pub struct Restorable {
    pub id: String,
    pub kind: Kind,
    /// When it closed or ended, in seconds since 1970.
    pub date: f64,
    /// The same, as the desktop writes it.
    pub when: String,
    pub window_count: usize,
    /// Their titles and URLs.
    pub pages: Vec<(String, String)>,
}

/// Something and its names.
pub struct Listed<T> {
    pub it: T,
    names: Vec<Candidate>,
}

impl Listed<Tab> {
    pub fn name(&self) -> &Candidate {
        &self.names[0]
    }
}

impl Listed<Restorable> {
    /// One of its pages', by that or by what it is; or with no page, what it is alone.
    pub fn name(&self, page: Option<usize>) -> &Candidate {
        &self.names[page.unwrap_or(self.it.pages.len())]
    }
}

/// Has the UI look for what a search found.
pub type Wake = Arc<dyn Fn() + Send + Sync>;

/// What a search was for, and what it found.
pub type PagesFound = (String, Vec<PageMatch>);

enum Job {
    SetText(i32, String),
    Keep(HashSet<i32>),
    Search { text: String, candidates: Vec<PageCandidate>, reply: Sender<PagesFound>, wake: Wake },
}

pub type SharedIndex = Rc<RefCell<Index>>;

pub struct Index {
    pub tabs: Vec<Listed<Tab>>,
    /// Most recent first.
    pub restorables: Vec<Listed<Restorable>>,
    /// The pages' text is searched on a thread of its own, in the order it's asked.
    jobs: Sender<Job>,
}

impl Default for Index {
    fn default() -> Self {
        let (jobs, receiver) = channel();
        thread::spawn(move || run(&receiver));
        Self { tabs: vec![], restorables: vec![], jobs }
    }
}

impl Index {
    pub fn set_tabs(&mut self, tabs: Vec<Tab>) {
        self.do_soon(Job::Keep(tabs.iter().map(|tab| tab.id).collect()));
        let mut old = std::mem::take(&mut self.tabs);
        let list = |tab: Tab| {
            let is_same = |old: &Listed<Tab>| {
                (old.it.id, &old.it.title, &old.it.url) == (tab.id, &tab.title, &tab.url)
            };
            let names = match old.iter().position(is_same) {
                Some(at) => old.swap_remove(at).names,
                None => vec![Candidate::page(&tab.title, &tab.full_url(), &[])],
            };
            Listed { it: tab, names }
        };
        self.tabs = tabs.into_iter().map(list).collect();
    }

    pub fn set_restorables(&mut self, restorables: Vec<Restorable>) {
        // What an ID names never changes.
        let mut old = std::mem::take(&mut self.restorables);
        let list = |it: Restorable| {
            let names = match old.iter().position(|old| old.it.id == it.id) {
                Some(at) => old.swap_remove(at).names,
                None => {
                    let aliases = it.kind.aliases();
                    let page =
                        |(title, url): &(String, String)| Candidate::page(title, url, &aliases);
                    it.pages.iter().map(page).chain([Candidate::unnamed(&aliases)]).collect()
                }
            };
            Listed { it, names }
        };
        self.restorables = restorables.into_iter().map(list).collect();
    }

    pub fn set_page_text(&self, tab: i32, text: String) {
        self.do_soon(Job::SetText(tab, text));
    }

    pub(super) fn search_pages(
        &self,
        text: String,
        candidates: Vec<PageCandidate>,
        reply: Sender<PagesFound>,
        wake: Wake,
    ) {
        self.do_soon(Job::Search { text, candidates, reply, wake });
    }

    fn do_soon(&self, job: Job) {
        // The thread runs for as long as this does.
        let _ = self.jobs.send(job);
    }
}

fn run(jobs: &Receiver<Job>) {
    let mut pages = Pages::default();
    for job in jobs {
        match job {
            Job::SetText(tab, text) => pages.set_text(tab, &text),
            Job::Keep(tabs) => pages.keep(&tabs),
            Job::Search { text, candidates, reply, wake } => {
                let found = pages.search(&Query::new(&text), &candidates);
                // The window may have closed.
                if reply.send((text, found)).is_ok() {
                    wake();
                }
            }
        }
    }
}
