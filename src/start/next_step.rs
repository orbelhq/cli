use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};

use super::start_log::StartLog;
use crate::failure::Failure;
use crate::project::Project;
use crate::routes;

/// The question to the project, while its API runs. Dropping it ends the program that answers.
pub(super) struct NextStep {
    is_over: Arc<AtomicBool>,
    question: Option<JoinHandle<Result<(), Failure>>>,
}

impl NextStep {
    pub(super) fn ask(project: &Project, log: &Arc<StartLog>) -> Self {
        let is_over = Arc::new(AtomicBool::new(false));
        let must_stop = Arc::clone(&is_over);
        let project = project.clone();
        let log = Arc::clone(log);
        let question = thread::spawn(move || {
            let answer = routes::next_step(&project, || must_stop.load(Ordering::Relaxed));

            // The API runs without this advice, so a failure here stops nothing.
            answer
                .ok()
                .flatten()
                .map_or(Ok(()), |text| log.write_line(text))
        });

        Self {
            is_over,
            question: Some(question),
        }
    }
}

impl Drop for NextStep {
    fn drop(&mut self) {
        self.is_over.store(true, Ordering::Relaxed);

        if let Some(question) = self.question.take() {
            drop(question.join());
        }
    }
}
