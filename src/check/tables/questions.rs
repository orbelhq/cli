use std::collections::{BTreeMap, BTreeSet, HashSet, VecDeque};

use crate::check::php_code::{PhpCode, ReferenceKind};
use crate::check::source_file::SourceFile;
use crate::check::tables::owners::TableOwners;
use crate::check::tables::sql;
use crate::check::violation::{Diagnostic, Violation};

/// A gateway that reads the table of another domain.
struct Question<'project> {
    path: &'project str,
    line: u32,
    from: &'project str,
    to: &'project str,
}

type AskedDomains<'project> = BTreeMap<&'project str, BTreeSet<&'project str>>;

/// Two domains that ask each other never know which one decides.
pub(crate) fn check(files: &[(SourceFile, PhpCode)], owners: &TableOwners<'_>) -> Vec<Diagnostic> {
    let questions: Vec<Question<'_>> = files
        .iter()
        .filter(|(file, _)| file.is_gateway())
        .flat_map(|(file, code)| questions_of(file, code, owners))
        .collect();
    let mut asked = AskedDomains::new();
    let mut reported = HashSet::new();

    for question in &questions {
        asked.entry(question.from).or_default().insert(question.to);
    }

    questions
        .iter()
        .filter(|question| reported.insert((question.path, question.to)))
        .filter_map(|question| {
            let way_back = shortest_way(&asked, question.to, question.from)?;

            Some(asks_back(question.from, &way_back).at(question.path, Some(question.line)))
        })
        .collect()
}

fn questions_of<'project>(
    file: &'project SourceFile,
    code: &'project PhpCode,
    owners: &TableOwners<'project>,
) -> Vec<Question<'project>> {
    code.references
        .iter()
        .flat_map(|reference| {
            let tables = match &reference.kind {
                ReferenceKind::Text(text) => sql::named_tables(&sql::parse_text(text)),
                _ => Vec::new(),
            };

            tables
                .into_iter()
                .flat_map(|table| owners.others(&file.domain, &table))
                .map(|to| Question {
                    path: &file.path,
                    line: reference.line,
                    from: &file.domain,
                    to,
                })
        })
        .collect()
}

/// The domains from one to the other, both included.
fn shortest_way<'project>(
    asked: &AskedDomains<'project>,
    from: &'project str,
    to: &str,
) -> Option<Vec<&'project str>> {
    let mut pending = VecDeque::from([vec![from]]);
    let mut visited = HashSet::new();

    while let Some(way) = pending.pop_front() {
        let last = *way.last()?;

        if last == to {
            return Some(way);
        }

        if visited.insert(last) {
            let next = asked.get(last).into_iter().flatten();
            pending.extend(next.map(|domain| [way.as_slice(), &[*domain]].concat()));
        }
    }

    None
}

fn asks_back(domain: &str, way_back: &[&str]) -> Violation {
    Violation::new(
        "S14",
        format!(
            "two domains do not ask each other before they decide, {domain} asks {}",
            way_back.join(", which asks ")
        ),
        "Let one of them listen to an event of the other",
    )
}
