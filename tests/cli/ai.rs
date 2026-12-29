use std::fs;
use std::os::unix::fs::symlink;

use crate::sandbox::{Sandbox, text};

const KERNEL: &str = "vendor/orbel/framework/ai";
const REVIEW: &str = ".agents/skills/review/SKILL.md";
const EXPLAIN: &str = ".agents/skills/explain/SKILL.md";
const LOCK: &str = ".agents/orbel.lock";

fn project() -> Sandbox {
    let project = Sandbox::with_program("4.0.0", "exit 9");
    write_kernel_file(&project, "AGENTS.md", "How to work here.\n");
    write_kernel_file(&project, "kernel.md", "What the kernel gives.\n");
    write_kernel_file(&project, "reviewer.md", "You review.\n");
    write_kernel_file(&project, "skills/review/SKILL.md", "Review.\n");
    write_kernel_file(&project, "skills/explain/SKILL.md", "Explain.\n");

    project
}

fn write_kernel_file(project: &Sandbox, name: &str, text: &str) {
    project.write(&format!("{KERNEL}/{name}"), text);
}

fn ai(project: &Sandbox) -> String {
    let output = project.orbel(&["ai", "sync"]).output().unwrap();
    assert!(output.status.success(), "{}", text(&output.stderr));

    text(&output.stdout)
}

fn refusal(project: &Sandbox) -> String {
    let output = project.orbel(&["ai", "sync"]).output().unwrap();
    assert_eq!(output.status.code(), Some(1));

    text(&output.stderr)
}

#[test]
fn ai_writes_each_file_at_its_place() {
    let project = project();
    // The command never runs the project, so broken code is no problem.
    project.write("src/Orders/Domain/Order.php", "<?php broken(");

    assert_eq!(
        ai(&project),
        "The files for AI tools: 6 added, 0 updated, 0 deleted.\n"
    );
    assert!(project.read("AGENTS.md").contains("\nHow to work here.\n"));
    assert_eq!(project.read("CLAUDE.md"), "@AGENTS.md\n");
    assert_eq!(
        project.read(".agents/kernel.md"),
        "What the kernel gives.\n"
    );
    assert_eq!(project.read(".claude/agents/reviewer.md"), "You review.\n");
    assert_eq!(project.read(REVIEW), "Review.\n");
    assert_eq!(project.read(LOCK).lines().count(), 5);
    assert!(!project.path(".claude/skills").exists());
}

#[test]
fn ai_changes_nothing_the_second_time() {
    let project = project();
    ai(&project);
    let written = fs::metadata(project.path(LOCK))
        .unwrap()
        .modified()
        .unwrap();

    assert_eq!(ai(&project), "The files for AI tools: nothing to change.\n");
    assert_eq!(
        fs::metadata(project.path(LOCK))
            .unwrap()
            .modified()
            .unwrap(),
        written
    );
}

#[test]
fn ai_follows_the_kernel_and_repairs_what_is_missing() {
    let project = project();
    ai(&project);
    write_kernel_file(&project, "AGENTS.md", "How to work now.\n");
    write_kernel_file(&project, "skills/review/SKILL.md", "Review better.\n");
    fs::remove_file(project.path(EXPLAIN)).unwrap();

    assert!(ai(&project).contains("1 added, 2 updated, 0 deleted"));
    assert_eq!(project.read(REVIEW), "Review better.\n");
    assert_eq!(project.read(EXPLAIN), "Explain.\n");
    assert!(project.read("AGENTS.md").contains("How to work now."));
    assert!(!project.read("AGENTS.md").contains("How to work here."));
}

#[test]
fn ai_keeps_what_a_person_changed_and_says_it() {
    let project = project();
    ai(&project);
    project.write(REVIEW, "My review.\n");
    write_kernel_file(&project, "skills/review/SKILL.md", "Review better.\n");

    for _ in 0..2 {
        assert!(ai(&project).contains(&format!("Not touched: {REVIEW}, that you changed.")));
        assert_eq!(project.read(REVIEW), "My review.\n");
    }

    project.write(REVIEW, "Review.\n");
    assert!(ai(&project).contains("1 updated"));
    assert_eq!(project.read(REVIEW), "Review better.\n");
}

#[test]
fn ai_adds_its_part_to_the_files_of_a_person() {
    let project = project();
    project.write("AGENTS.md", "Our rules.\n");
    project.write("CLAUDE.md", "Speak French.\n");
    project.write(REVIEW, "My review.\n");
    project.write(".agents/skills/refunds/SKILL.md", "Mine.\n");

    assert!(ai(&project).contains(&format!("Not touched: {REVIEW}")));
    assert!(
        project
            .read("AGENTS.md")
            .starts_with("Our rules.\n\n<!-- orbel")
    );
    assert_eq!(project.read("CLAUDE.md"), "Speak French.\n\n@AGENTS.md\n");
    assert_eq!(project.read(REVIEW), "My review.\n");

    project.write(
        "AGENTS.md",
        &project.read("AGENTS.md").replace("work here", "play here"),
    );
    assert!(ai(&project).contains("Not touched: AGENTS.md"));
    assert!(project.read("AGENTS.md").contains("play here"));
    assert_eq!(project.read(".agents/skills/refunds/SKILL.md"), "Mine.\n");
}

#[test]
fn ai_never_adds_its_part_twice_when_a_mark_is_lost() {
    let project = project();
    ai(&project);
    let written = project.read("AGENTS.md");

    for mark in ["<!-- orbel", "<!-- /orbel -->"] {
        let damaged = written.replace(mark, "");
        project.write("AGENTS.md", &damaged);

        assert!(ai(&project).contains("Not touched: AGENTS.md"));
        assert_eq!(project.read("AGENTS.md"), damaged);
    }
}

#[test]
fn ai_deletes_a_skill_that_orbel_no_longer_gives() {
    let project = project();
    ai(&project);
    fs::remove_dir_all(project.path(&format!("{KERNEL}/skills/explain"))).unwrap();

    assert!(ai(&project).contains("1 deleted"));
    assert!(!project.path(".agents/skills/explain").exists());

    project.write(REVIEW, "My review.\n");
    fs::remove_dir_all(project.path(&format!("{KERNEL}/skills/review"))).unwrap();
    fs::create_dir_all(project.path(&format!("{KERNEL}/skills"))).unwrap();

    assert!(ai(&project).contains("so it is yours now"));
    assert_eq!(project.read(REVIEW), "My review.\n");
    assert!(!ai(&project).contains(REVIEW));
}

#[test]
fn ai_writes_nothing_outside_of_the_project() {
    let project = project();
    let outside = Sandbox::with_program("4.0.0", "exit 9");
    fs::create_dir_all(project.path(".agents")).unwrap();
    symlink(&outside.root, project.path(".agents/skills")).unwrap();
    outside.write("CLAUDE.md", "Theirs.\n");
    symlink(outside.path("CLAUDE.md"), project.path("CLAUDE.md")).unwrap();

    assert!(ai(&project).contains(&format!("Not touched: {REVIEW}, behind a link")));
    assert!(!outside.path("review").exists());
    assert_eq!(outside.read("CLAUDE.md"), "Theirs.\n");
}

#[test]
fn ai_deletes_nothing_outside_of_the_project() {
    let project = project();
    ai(&project);
    // The checksum is right: only the place protects this file.
    project.write("notes.md", "Review.\n");
    let review = project.read(LOCK);
    let review = review.lines().find(|line| line.ends_with(REVIEW)).unwrap();
    let trap = review.replace(REVIEW, ".agents/skills/../../notes.md");
    project.write(LOCK, &format!("{}{trap}\n", project.read(LOCK)));

    ai(&project);
    assert_eq!(project.read("notes.md"), "Review.\n");
}

#[test]
fn ai_refuses_a_folder_of_agents_that_is_a_link() {
    let project = project();
    let outside = Sandbox::with_program("4.0.0", "exit 9");
    symlink(&outside.root, project.path(".agents")).unwrap();

    assert!(refusal(&project).contains(".agents/orbel.lock is behind a link"));
    assert!(!project.path("AGENTS.md").exists());
}

#[test]
fn ai_says_when_the_kernel_brings_no_text() {
    let project = Sandbox::with_program("4.0.0", "exit 9");
    assert!(refusal(&project).contains("composer install"));
}

#[test]
fn ai_alone_writes_nothing_and_says_what_to_write() {
    let project = project();

    let output = project.orbel(&["ai"]).output().unwrap();

    assert_eq!(output.status.code(), Some(2));
    assert_eq!(text(&output.stderr), "Write: orbel ai sync\n");
    assert!(!project.path("AGENTS.md").exists());
}
