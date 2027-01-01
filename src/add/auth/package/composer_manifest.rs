use std::collections::BTreeMap;
use std::path::Path;

use jsonc_parser::ParseOptions;
use jsonc_parser::cst::{CstInputValue, CstRootNode};
use serde_json::Value;

use crate::failure::Failure;
use crate::folder::Folder;
use crate::project::copied_code::Origin;

/// The `composer.json` of a project or of a package.
pub(super) struct ComposerManifest {
    values: Value,
    /// The text of the person, which keeps its form around what is added.
    text: CstRootNode,
}

impl ComposerManifest {
    pub(super) const FILE: &str = "composer.json";

    pub(super) fn read(folder: &Path) -> Result<Self, Failure> {
        let text = Folder::new(folder).read(Self::FILE)?.unwrap_or_default();

        Self::parse(&text)
    }

    fn parse(text: &str) -> Result<Self, Failure> {
        let what = format!("Cannot read {}", Self::FILE);

        Ok(Self {
            values: serde_json::from_str(text).map_err(Failure::during(&what))?,
            text: CstRootNode::parse(text, &ParseOptions::default())
                .map_err(Failure::during(&what))?,
        })
    }

    /// The text of the project, which reads `package` from its own `folder`.
    pub(super) fn with_a_copy(
        self,
        folder: &str,
        package: &Self,
        origin: &Origin,
    ) -> Result<String, Failure> {
        self.prefer(folder, origin)
            .and_then(|()| self.require_for_tests(&self.missing_for_the_tests_of(package)))
            .and_then(|()| self.load_the_tests_of(folder, package))
            .ok_or_else(|| {
                Failure::refused(format!(
                    "{} is not correct, so nothing was written. Run: composer validate",
                    Self::FILE
                ))
            })?;

        Ok(self.text.to_string())
    }

    /// Composer takes the first repository that has the package.
    fn prefer(&self, folder: &str, origin: &Origin) -> Option<()> {
        let versions = object([(&origin.package, origin.version.as_str().into())]);
        let options = object([("symlink", true.into()), ("versions", versions)]);
        let repository = object([
            ("type", "path".into()),
            ("url", folder.into()),
            ("options", options),
        ]);
        let root = self.text.object_value()?;

        match root.object_value("repositories") {
            Some(named) => drop(named.insert(0, folder, repository)),
            None => drop(
                root.array_value_or_create("repositories")?
                    .insert(0, repository),
            ),
        }

        Some(())
    }

    fn require_for_tests(&self, packages: &BTreeMap<&str, &str>) -> Option<()> {
        if packages.is_empty() {
            return Some(());
        }
        let required = self
            .text
            .object_value()?
            .object_value_or_create("require-dev")?;

        for (name, versions) in packages {
            required.append(name, (*versions).into());
        }

        Some(())
    }

    fn load_the_tests_of(&self, folder: &str, package: &Self) -> Option<()> {
        let known = self
            .text
            .object_value()?
            .object_value_or_create("autoload-dev")?
            .object_value_or_create("psr-4")?;

        for (namespace, paths) in package.objects("/autoload-dev/psr-4") {
            let before = self.value("/autoload-dev/psr-4", namespace);
            let mut all = before.map_or(Vec::new(), |paths| paths_of(paths, ""));
            all.extend(paths_of(paths, &format!("{folder}/")));
            let all = CstInputValue::Array(all);

            match known.get(namespace) {
                Some(line) => line.set_value(all),
                None => drop(known.append(namespace, all)),
            }
        }

        Some(())
    }

    /// The versions of each package that only the tests of `package` ask for, by its name.
    pub(super) fn missing_for_the_tests_of<'package>(
        &self,
        package: &'package Self,
    ) -> BTreeMap<&'package str, &'package str> {
        package
            .objects("/require-dev")
            // The others are PHP and its extensions.
            .filter(|(name, _)| name.contains('/') && !self.requires(name))
            .filter_map(|(name, versions)| Some((name.as_str(), versions.as_str()?)))
            .collect()
    }

    fn requires(&self, package: &str) -> bool {
        self.value("/require", package).is_some() || self.value("/require-dev", package).is_some()
    }

    fn value(&self, place: &str, name: &str) -> Option<&Value> {
        self.values.pointer(place)?.get(name)
    }

    fn objects(&self, place: &str) -> impl Iterator<Item = (&String, &Value)> {
        let list = self.values.pointer(place).and_then(Value::as_object);

        list.into_iter().flatten()
    }
}

fn object<const COUNT: usize>(fields: [(&str, CstInputValue); COUNT]) -> CstInputValue {
    let fields = fields.into_iter();

    CstInputValue::Object(
        fields
            .map(|(name, value)| (name.to_owned(), value))
            .collect(),
    )
}

/// Composer accepts one path or a list of them.
fn paths_of(paths: &Value, folder: &str) -> Vec<CstInputValue> {
    let paths = match paths {
        Value::Array(paths) => paths.as_slice(),
        path => std::slice::from_ref(path),
    };

    paths
        .iter()
        .filter_map(Value::as_str)
        .map(|path| format!("{folder}{path}").into())
        .collect()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    const PACKAGE: &str = r#"{
        "require-dev": {"ext-pdo": "*", "a/a": "2", "b/b": "2", "c/c": "2"},
        "autoload-dev": {"psr-4": {"Members\\": ["a/"], "T\\": "tests/"}}
    }"#;

    fn with_a_copy(project: &str) -> Result<String, Failure> {
        let origin = Origin {
            package: "orbel/auth".to_owned(),
            version: "4.0.1".to_owned(),
        };
        let package = ComposerManifest::parse(PACKAGE)?;

        ComposerManifest::parse(project)?.with_a_copy("packages/auth", &package, &origin)
    }

    fn values_with_a_copy(project: &str) -> Result<Value, Failure> {
        Ok(ComposerManifest::parse(&with_a_copy(project)?)?.values)
    }

    #[test]
    fn keeps_each_line_of_the_person() -> Result<(), Failure> {
        for text in [
            "{\n  \"extra\": {\"a\": [1,2], \"b\": 1.0, \"c\": \"\\u00e9\\/\"}\n}\n",
            "{\n  \"n\": 12345678901234567890123\n}\n",
            "{\r\n\t\"type\" : \"project\"\r\n}",
        ] {
            let written = with_a_copy(text)?;

            let kept = text.trim_end().trim_end_matches('}').trim_end();
            assert!(written.starts_with(kept), "{written}");
            assert_eq!(written.contains("\r\n"), text.contains("\r\n"));
            assert_eq!(
                written.matches('\n').count(),
                written.lines().count() - usize::from(!text.ends_with('\n'))
            );
        }

        Ok(())
    }

    #[test]
    fn puts_the_copy_before_the_other_repositories() -> Result<(), Failure> {
        for repositories in [r#"[{"url": "b"}]"#, r#"{"b": {"url": "b"}}"#] {
            let text = with_a_copy(&format!("{{\"repositories\": {repositories}}}"))?;

            let copy = text.find("\"packages/auth\"");
            assert!(copy.is_some() && copy < text.find("\"b\""), "{text}");
        }

        Ok(())
    }

    #[test]
    fn asks_only_for_the_packages_that_the_project_does_not_have() -> Result<(), Failure> {
        let values =
            values_with_a_copy(r#"{"require": {"a/a": "1"}, "require-dev": {"b/b": "1"}}"#)?;

        assert_eq!(values["require"], json!({"a/a": "1"}));
        assert_eq!(values["require-dev"], json!({"b/b": "1", "c/c": "2"}));
        Ok(())
    }

    #[test]
    fn adds_the_tests_to_a_namespace_that_exists() -> Result<(), Failure> {
        let values = values_with_a_copy(r#"{"autoload-dev": {"psr-4": {"Members\\": "mine/"}}}"#)?;

        assert_eq!(
            values["autoload-dev"]["psr-4"],
            json!({
                "Members\\": ["mine/", "packages/auth/a/"],
                "T\\": ["packages/auth/tests/"],
            })
        );
        Ok(())
    }

    #[test]
    fn refuses_a_list_with_a_wrong_form() {
        for text in [
            "[]",
            r#"{"repositories": "here"}"#,
            r#"{"require-dev": []}"#,
            r#"{"autoload-dev": {"psr-4": []}}"#,
        ] {
            assert!(with_a_copy(text).is_err(), "{text}");
        }
    }
}
