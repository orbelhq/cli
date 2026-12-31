use std::fmt::{self, Display};

use crate::routes::summary::Recurrence;

/// `every day at 03:00 UTC`.
impl Display for Recurrence {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Every { every } => write!(formatter, "every {every}"),
            Self::Cron { cron, time_zone } => match hour_of_each_day(cron) {
                Some(hour) => write!(formatter, "every day at {hour} {time_zone}"),
                None => write!(formatter, "cron {cron} {time_zone}"),
            },
        }
    }
}

fn hour_of_each_day(cron: &str) -> Option<String> {
    let fields: Vec<&str> = cron.split_whitespace().collect();
    let [minute, hour, "*", "*", "*"] = fields.as_slice() else {
        return None;
    };
    let (minute, hour): (u8, u8) = (minute.parse().ok()?, hour.parse().ok()?);

    Some(format!("{hour:02}:{minute:02}"))
}
