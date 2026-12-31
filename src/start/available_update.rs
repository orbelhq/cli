use std::sync::Arc;
use std::thread;

use super::start_log::StartLog;
use crate::self_update;

/// Runs on the side: without network, the start must not wait.
pub(super) fn write(log: &Arc<StartLog>) {
    let log = Arc::clone(log);

    if log.is_terminal {
        thread::spawn(move || match self_update::available_update() {
            Ok(Some(text)) => log.write_line(&text),
            Ok(None) | Err(_) => Ok(()),
        });
    }
}
