use std::io::{self, IsTerminal, Write};

use crate::failure::Failure;
use crate::print;

/// Nothing without a terminal: an AI or a CI never waits.
pub(crate) fn ask(question: &str) -> Result<Option<String>, Failure> {
    if !io::stdin().is_terminal() {
        return Ok(None);
    }

    print(question)?;
    io::stdout()
        .flush()
        .map_err(Failure::during("Cannot ask"))?;

    let mut answer = String::new();
    io::stdin()
        .read_line(&mut answer)
        .map_err(Failure::during("Cannot read the answer"))?;

    Ok(Some(answer.trim().to_owned()))
}
