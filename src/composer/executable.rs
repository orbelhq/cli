use std::env;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Read};
use std::os::unix::fs::PermissionsExt;
use std::path::{self, Path, PathBuf};

use crate::failure::Failure;

const LONGEST_FIRST_LINE: u64 = 200;

/// The first of the `PATH`, as a terminal finds it. It is used from other folders too.
pub(super) fn find() -> Result<PathBuf, Failure> {
    let folders = env::var_os("PATH").unwrap_or_default();

    env::split_paths(&folders)
        .map(|folder| folder.join("composer"))
        .find(|path| is_executable(path))
        .map(path::absolute)
        .ok_or_else(|| {
            Failure::refused(
                "Composer is missing. Install it from https://getcomposer.org/download/, then \
                 try again.",
            )
        })?
        .map_err(Failure::during("Cannot find the folder of composer"))
}

fn is_executable(path: &Path) -> bool {
    fs::metadata(path).is_ok_and(|file| file.is_file() && file.permissions().mode() & 0o111 != 0)
}

pub(super) fn is_written_in_php(composer: &Path) -> Result<bool, Failure> {
    let failure = || Failure::during(format!("Cannot read {}", composer.display()));
    let file = File::open(composer).map_err(failure())?;
    let mut first_line = Vec::new();
    BufReader::new(file.take(LONGEST_FIRST_LINE))
        .read_until(b'\n', &mut first_line)
        .map_err(failure())?;

    Ok(starts_php(&String::from_utf8_lossy(&first_line)))
}

/// `<?php`, `#!/usr/bin/php`, or `#!/usr/bin/env -S php -d memory_limit=-1`
fn starts_php(first_line: &str) -> bool {
    let Some(program) = first_line.strip_prefix("#!") else {
        return first_line.starts_with("<?php");
    };

    program
        .split_whitespace()
        .map(|word| word.rsplit('/').next().unwrap_or(word))
        .find(|word| *word != "env" && !word.starts_with('-'))
        .is_some_and(|name| name.starts_with("php"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_a_program_in_php() {
        for line in [
            "<?php\n",
            "#!/usr/bin/env php\n",
            "#!/usr/bin/env -S php -d memory_limit=-1\n",
            "#!/opt/homebrew/bin/php8.5\n",
        ] {
            assert!(starts_php(line), "{line}");
        }
    }

    #[test]
    fn leaves_a_script_of_the_terminal_alone() {
        for line in [
            "#!/bin/sh\n",
            "#!/opt/php-tools/bash\n",
            "#!/usr/bin/env bash\n",
            "exec php /usr/local/bin/composer \"$@\"\n",
            "",
        ] {
            assert!(!starts_php(line), "{line}");
        }
    }
}
