/// The order of PHP-CS-Fixer, for the lines that follow each other.
pub(crate) fn in_order(text: &str) -> String {
    let lines: Vec<_> = text.split_inclusive('\n').collect();

    lines
        .chunk_by(|first, second| class_of(first).is_some() && class_of(second).is_some())
        .flat_map(|group| {
            let mut group = group.to_vec();
            group.sort_by_key(|line| class_of(line).map(rank));
            group
        })
        .collect()
}

/// A space comes before all the letters, and capitals do not count.
pub(super) fn rank(class: &str) -> String {
    class.replace('\\', " ").to_ascii_lowercase()
}

fn class_of(line: &str) -> Option<&str> {
    line.strip_prefix("use ")?
        .trim_end()
        .strip_suffix(';')
        .filter(|class| !class.contains(' '))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_class_comes_before_the_ones_of_its_folder_and_capitals_do_not_count() {
        let text = "<?php\n\nuse App\\OrderId;\nuse App\\ordering\\Zone;\nuse App\\Order\\Line;\n\
                    use App\\Order;\n\nuse Z;\nfinal class B {}\n";

        assert_eq!(
            in_order(text),
            "<?php\n\nuse App\\Order;\nuse App\\Order\\Line;\nuse App\\OrderId;\n\
             use App\\ordering\\Zone;\n\nuse Z;\nfinal class B {}\n"
        );
    }

    #[test]
    fn leaves_what_is_no_class_alone() {
        let text =
            "use function b\\c;\nuse function a\\c;\n    use SecondTrait;\n    use FirstTrait;\n";

        assert_eq!(in_order(text), text);
    }
}
