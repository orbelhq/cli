use std::cell::Cell;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM};
use signal_hook::flag;

use crate::failure::Failure;

/// Remembers that somebody asked to stop: Ctrl+C, a closed terminal, or another program.
pub(super) struct Interruption {
    signal: Arc<AtomicBool>,
    is_asked: Cell<bool>,
}

impl Interruption {
    pub(super) fn listen() -> Result<Self, Failure> {
        let signal = Arc::new(AtomicBool::new(false));

        for number in [SIGINT, SIGTERM, SIGHUP] {
            flag::register(number, Arc::clone(&signal))
                .map_err(Failure::during("Cannot listen to Ctrl+C"))?;
        }

        Ok(Self {
            signal,
            is_asked: Cell::new(false),
        })
    }

    pub(super) fn is_asked(&self) -> bool {
        let is_asked = self.is_asked.get() || self.signal.swap(false, Ordering::Relaxed);
        self.is_asked.set(is_asked);

        is_asked
    }

    /// Somebody asked again, because the stop takes too long.
    pub(super) fn is_insisted(&self) -> bool {
        let was_asked = self.is_asked.get();

        was_asked && self.signal.load(Ordering::Relaxed)
    }
}
