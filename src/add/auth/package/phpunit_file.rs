use roxmltree::{Document, Node};

use crate::failure::Failure;
use crate::folder::Folder;

pub(super) const FILE: &str = "phpunit.xml";

/// `phpunit.xml`, where `PHPUnit` also finds the tests of the copied package.
pub(super) fn with_the_tests_of(package: &str, project: &Folder<'_>) -> Result<String, Failure> {
    let text = project.read(FILE)?.unwrap_or_default();

    with_tests(&text, package).ok_or_else(|| {
        Failure::refused(format!(
            "orbel cannot add the tests of {package} to {FILE}, so nothing was written. Add this \
             yourself inside <testsuites>, then try again:\n\
             <testsuite name=\"{}\"><directory>{package}/tests</directory></testsuite>",
            name_of(package)
        ))
    })
}

fn with_tests(text: &str, package: &str) -> Option<String> {
    let document = Document::parse(text).ok()?;
    let suites = document
        .root_element()
        .children()
        .find(|node| node.has_tag_name("testsuites"))?;
    let tests = format!("{package}/tests");

    if suites.descendants().any(|node| names_folder(node, &tests)) {
        return Some(text.to_owned());
    }

    let last = suites.last_element_child()?.range();
    let (before, after) = text.split_at_checked(last.end)?;
    let line = text.get(..last.start)?.rsplit('\n').next()?;
    let indentation: String = line
        .chars()
        .take_while(|sign| sign.is_whitespace())
        .collect();
    let name = name_of(package);

    let end = if text.contains("\r\n") { "\r\n" } else { "\n" };

    Some(format!(
        "{before}{end}{indentation}<testsuite name=\"{name}\">{end}\
         {indentation}    <directory>{tests}</directory>{end}\
         {indentation}</testsuite>{after}"
    ))
}

fn names_folder(node: Node<'_, '_>, folder: &str) -> bool {
    let named = node.text().unwrap_or_default().trim();
    let named = named.trim_start_matches("./").trim_end_matches('/');

    node.has_tag_name("directory") && named == folder
}

fn name_of(package: &str) -> &str {
    package.rsplit('/').next().unwrap_or(package)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PROJECT: &str = "\
<phpunit>
    <testsuites>
        <testsuite name=\"project\"><directory>tests</directory></testsuite>
    </testsuites>
</phpunit>
";

    #[test]
    fn adds_the_tests_after_those_of_the_project() {
        let expected = PROJECT.replace(
            "\n    </testsuites>",
            "\n        <testsuite name=\"auth\">
            <directory>packages/auth/tests</directory>
        </testsuite>\n    </testsuites>",
        );

        for end in ["\n", "\r\n"] {
            assert_eq!(
                with_tests(&PROJECT.replace('\n', end), "packages/auth"),
                Some(expected.replace('\n', end))
            );
        }
    }

    #[test]
    fn keeps_the_line_that_the_person_added() {
        for folder in [" packages/auth/tests ", "./packages/auth/tests/"] {
            let file = PROJECT.replace(">tests<", &format!(">{folder}<"));

            assert_eq!(with_tests(&file, "packages/auth"), Some(file));
        }
    }

    #[test]
    fn knows_no_place_in_a_file_without_a_suite() {
        for file in [
            "",
            "<phpunit>",
            "<phpunit/>",
            "<phpunit><testsuites/></phpunit>",
            "<phpunit><!-- <testsuites><testsuite/></testsuites> --></phpunit>",
        ] {
            assert_eq!(with_tests(file, "packages/auth"), None, "{file}");
        }
    }
}
