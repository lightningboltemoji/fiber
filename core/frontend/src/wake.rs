//! Calls the host back when the UI has something to do later, such as a tooltip.

use std::{
    ffi::c_void,
    sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel},
    thread,
    time::{Duration, Instant},
};

#[derive(Clone)]
pub struct Waker(Sender<Option<Instant>>);

struct Host(extern "C" fn(*mut c_void), *mut c_void);
// `fiber_ui.h` has it called on any thread.
unsafe impl Send for Host {}

impl Waker {
    /// `wake` can be called after this is gone.
    pub fn new(wake: extern "C" fn(*mut c_void), data: *mut c_void) -> Self {
        let (sender, receiver) = channel();
        let host = Host(wake, data);
        thread::spawn(move || run(&host, &receiver));
        Self(sender)
    }

    /// In place of the last time it was given.
    pub fn wake_in(&self, seconds: Option<f64>) {
        let due =
            seconds.map(|seconds| Instant::now() + Duration::from_secs_f64(seconds.min(3600.)));
        // The thread runs for as long as this does, or a copy of it.
        let _ = self.0.send(due);
    }
}

fn run(Host(wake, data): &Host, receiver: &Receiver<Option<Instant>>) {
    let mut due: Option<Instant> = None;
    loop {
        let next = match due {
            // Before anything that would take its place.
            Some(at) if at <= Instant::now() => Err(RecvTimeoutError::Timeout),
            Some(at) => receiver.recv_timeout(at.saturating_duration_since(Instant::now())),
            None => receiver.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        due = match next {
            Ok(next) => next,
            Err(RecvTimeoutError::Timeout) => {
                wake(*data);
                None
            }
            Err(RecvTimeoutError::Disconnected) => return,
        };
    }
}
