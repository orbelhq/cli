/// The smallest and the largest that a caller can send.
#[derive(Clone, Copy)]
pub(super) struct Range {
    smallest: Option<i64>,
    largest: Option<i64>,
}

impl Range {
    /// The core writes the ends of an integer of PHP where there is no limit.
    pub(super) fn new(smallest: Option<i64>, largest: Option<i64>) -> Self {
        Self {
            smallest: smallest.filter(|limit| *limit != i64::MIN),
            largest: largest.filter(|limit| *limit != i64::MAX),
        }
    }

    /// None for the one that the core gives by itself.
    pub(super) fn unless(self, usual_largest: i64) -> Option<Self> {
        let is_usual = self.smallest.is_none() && self.largest == Some(usual_largest);

        (!is_usual).then_some(self)
    }

    /// `1 to 100 items`.
    pub(super) fn of(self, thing: &str) -> Option<String> {
        let ending = if self.largest.or(self.smallest) == Some(1) {
            ""
        } else {
            "s"
        };

        self.written()
            .map(|range| format!("{range} {thing}{ending}"))
    }

    pub(super) fn written(self) -> Option<String> {
        match (self.smallest, self.largest) {
            (Some(smallest), Some(largest)) if smallest == largest => Some(smallest.to_string()),
            (Some(smallest), Some(largest)) => Some(format!("{smallest} to {largest}")),
            (Some(smallest), None) => Some(format!("at least {smallest}")),
            (None, Some(largest)) => Some(format!("up to {largest}")),
            (None, None) => None,
        }
    }
}
