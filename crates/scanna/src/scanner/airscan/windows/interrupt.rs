use super::defaults::STOP;
use mio::{Poll, Waker};
use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use ureq::unversioned::transport::ShutdownHandle;

#[derive(Debug)]
pub(super) struct Interrupt {
    stopped: AtomicBool,
    waker: Waker,
}

impl Interrupt {
    pub(super) fn new(poll: &Poll) -> io::Result<Self> {
        Ok(Self {
            stopped: AtomicBool::new(false),
            waker: Waker::new(poll.registry(), STOP)?,
        })
    }

    pub(super) fn stopped(&self) -> bool {
        self.stopped.load(Ordering::Acquire)
    }
}

impl ShutdownHandle for Interrupt {
    fn shutdown(&self) {
        self.stopped.store(true, Ordering::Release);
        // The flag covers a missed wake when the poller closes concurrently.
        let _ = self.waker.wake();
    }
}
