use std::fs;
use std::process::Stdio;

use super::{COMPOSER, folder, new};
use crate::sandbox::{Sandbox, end_with, run, text, wait_until};

#[test]
fn a_failure_of_composer_leaves_no_folder() {
    for step in ["create-project", "install"] {
        let folder = folder();
        folder.write_program(
            "vendor/bin/composer",
            &COMPOSER.replace(
                "case \"$1\" in",
                &format!("case \"$1\" in {step}) exit 2 ;;"),
            ),
        );

        let (code, answer) = new(&folder, "shop --language php");

        assert_eq!(code, 1);
        assert!(answer.contains("shop was not created"), "{answer}");
        assert!(!folder.path("shop").exists(), "{step}");
    }
}

#[test]
fn a_failure_after_composer_leaves_no_folder() {
    let folder = folder();
    fs::remove_dir_all(folder.path("registry/vendor/orbel/framework/ai")).unwrap();

    let (code, answer) = new(&folder, "shop --language php");

    assert_eq!(code, 1, "{answer}");
    assert!(!folder.path("shop").exists());
}

#[test]
fn ctrl_c_leaves_no_folder_and_no_program() {
    for step in ["create-project", "install"] {
        let folder = folder();
        let wait = format!("case \"$1\" in {step}) echo $$ > \"${{0%/*}}/pid\"; exec sleep 60 ;;");
        folder.write_program(
            "vendor/bin/composer",
            &COMPOSER.replace("case \"$1\" in", &wait),
        );

        let answer = answer_to_ctrl_c(&folder);

        assert_eq!(answer, "Stopped. shop was not created.\n");
        assert!(!folder.path("shop").exists());
        let pid = folder.read("vendor/bin/pid");
        assert!(!run("kill", &["-0", pid.trim()]).status.success());
    }
}

#[test]
fn composer_can_delete_the_folder_before_orbel() {
    let folder = folder();
    folder.write_program(
        "vendor/bin/composer",
        "#!/bin/sh\ntrap 'rmdir shop; exit 1' TERM\necho $$ > \"${0%/*}/pid\"\n\
         while :; do sleep 0.1; done\n",
    );

    let answer = answer_to_ctrl_c(&folder);

    assert!(
        answer.ends_with("Stopped. shop was not created.\n"),
        "{answer}"
    );
    assert!(!folder.path("shop").exists());
}

fn answer_to_ctrl_c(folder: &Sandbox) -> String {
    let command = folder
        .orbel(&["new", "shop", "--language", "php"])
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    wait_until("Composer starts", || {
        !folder.read("vendor/bin/pid").is_empty()
    });

    text(&end_with("-INT", command).stderr)
}
