use std::fmt::{self, Display};

use crate::routes::summary::Rate;
use crate::routes::words;

const UNITS: [(u64, &str); 4] = [
    (86_400, "day"),
    (3_600, "hour"),
    (60, "minute"),
    (1, "second"),
];

/// `10 requests per hour for each caller`.
impl Display for Rate {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let requests = count(self.requests, "request");
        let duration = duration(self.seconds);
        let counted: Vec<String> = self.per.iter().map(|name| name_of(name)).collect();
        let group = words::group_of(&counted);

        write!(formatter, "{requests} per {duration} for each {group}")
    }
}

fn name_of(counted: &str) -> String {
    match counted {
        "ip" => "IP address".to_owned(),
        _ => counted.to_owned(),
    }
}

fn duration(seconds: u64) -> String {
    UNITS
        .into_iter()
        .find(|(length, _)| seconds.is_multiple_of(*length))
        .map(|(length, unit)| match seconds / length {
            1 => unit.to_owned(),
            number => count(number, unit),
        })
        .unwrap_or_default()
}

pub(super) fn count(number: u64, thing: &str) -> String {
    match number {
        1 => format!("1 {thing}"),
        _ => format!("{number} {thing}s"),
    }
}
