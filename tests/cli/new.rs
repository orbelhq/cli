mod failures;
mod refusals;
mod services;
mod users;

use std::fs;

use serde_json::{Value, json};

use crate::sandbox::Sandbox;

const COMPOSER: &str = r#"#!/bin/sh
echo "composer $*" >> "${0%/*}/../../composer.log"
case "$1" in
    create-project) cp -R registry/skeleton/. "$6"; exit ;;
esac
cp -R ../registry/vendor ../registry/composer.lock .
if [ "$1" = require ]; then
    cp -R ../registry/auth vendor/orbel/auth
    sed -i.old 's/"orbel\/framework"/"orbel\/auth": "4", &/' composer.json && rm composer.json.old
fi
"#;
const MANIFEST: &str = r#"{
    "name": "orbel/php",
    "description": "The starting point.",
    "type": "project",
    "keywords": [
        "api"
    ],
    "homepage": "https://orbelhq.com",
    "license": "MIT",
    "require": {
        "orbel/framework": "^4.0@beta"
    }
}
"#;
const SKELETON: [(&str, &str); 7] = [
    ("composer.json", MANIFEST),
    (".github/workflows/ci.yml", "on: push\n"),
    ("LICENSE", "MIT\n"),
    ("README.md", "# Orbel\n"),
    (
        ".env.example",
        "# Settings\nDATABASE_URL=sqlite:data/app.db\n",
    ),
    ("public/index.php", "<?php\n"),
    (
        "migrations/20270101_000000_create_locks.sql",
        "CREATE TABLE locks (id TEXT);\n",
    ),
];

/// A folder where somebody creates a project, and what Composer downloads.
fn folder() -> Sandbox {
    let folder = Sandbox::with_program("4.0.0", "");
    fs::remove_file(folder.path("composer.json")).unwrap();
    folder.write_program("vendor/bin/composer", COMPOSER);

    for (file, content) in SKELETON {
        folder.write(&format!("registry/skeleton/{file}"), content);
    }
    for (file, content) in [
        ("AGENTS.md", "<!-- orbel -->\nRules\n<!-- /orbel -->\n"),
        ("kernel.md", "What the core gives.\n"),
        ("reviewer.md", "Review.\n"),
        ("skills/add-rule/SKILL.md", "Add a rule.\n"),
    ] {
        folder.write(
            &format!("registry/vendor/orbel/framework/ai/{file}"),
            content,
        );
    }
    folder.write("registry/composer.lock", &folder.read("composer.lock"));

    folder
}

fn new(folder: &Sandbox, options: &str) -> (i32, String) {
    let words: Vec<_> = ["new"].into_iter().chain(options.split(' ')).collect();

    folder.answer(&words)
}

#[test]
fn creates_a_project_that_says_nothing_of_the_repository_of_orbel() {
    let folder = folder();

    let (code, answer) = new(&folder, "shop --language php");

    assert_eq!(code, 0, "{answer}");
    assert_eq!(
        answer,
        "shop is ready. Go to its folder: cd shop\nThen start it: orbel start\n"
    );
    assert_eq!(
        folder.read("composer.log"),
        "composer create-project --no-interaction --no-install --remove-vcs \
         orbel/php shop ^4.0@beta\n\
         composer install --no-interaction\n"
    );
    for absent in [".github", "LICENSE", "README.md", "compose.yaml", ".env"] {
        assert!(!folder.path(&format!("shop/{absent}")).exists(), "{absent}");
    }
    assert_eq!(
        serde_json::from_str::<Value>(&folder.read("shop/composer.json")).unwrap(),
        json!({"type": "project", "require": {"orbel/framework": "^4.0@beta"}})
    );
    for (file, content) in &SKELETON[5..] {
        assert_eq!(folder.read(&format!("shop/{file}")), *content);
    }
}

#[test]
fn uses_sqlite_when_no_database_is_chosen() {
    let folder = folder();

    for (name, options) in [("shop", ""), ("bar", " --database sqlite")] {
        assert_eq!(
            new(&folder, &format!("{name} --language php{options}")).0,
            0
        );

        assert_eq!(folder.read(&format!("{name}/.env.example")), SKELETON[4].1);
    }
}

#[test]
fn brings_the_files_for_ai_tools_of_the_installed_core() {
    let folder = folder();

    new(&folder, "shop --language php");

    assert!(folder.read("shop/AGENTS.md").contains("Rules"));
    assert!(folder.read("shop/CLAUDE.md").contains("@AGENTS.md"));
    assert!(
        folder
            .path("shop/.agents/skills/add-rule/SKILL.md")
            .exists()
    );
}
