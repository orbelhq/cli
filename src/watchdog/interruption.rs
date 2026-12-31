use std::cell::Cell;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM};
use signal_hook::flag;

use crate::failure::Failure;

pub(crate) struct Interruption {
    signal: Arc<AtomicBool>,
    is_received: Cell<bool>,
}

impl Interruption {
    pub(crate) fn listen() -> Result<Self, Failure> {
        let signal = Arc::new(AtomicBool::new(false));

        for number in [SIGINT, SIGTERM, SIGHUP] {
            flag::register(number, Arc::clone(&signal))
                .map_err(Failure::during("Cannot listen to Ctrl+C"))?;
        }

        Ok(Self {
            signal,
            is_received: Cell::new(false),
        })
    }

    pub(crate) fn is_received(&self) -> bool {
        let is_received = self.is_received.get() || self.signal.swap(false, Ordering::Relaxed);
        self.is_received.set(is_received);

        is_received
    }

    pub(crate) fn is_repeated(&self) -> bool {
        let was_received = self.is_received.get();

        was_received && self.signal.load(Ordering::Relaxed)
    }
}
