use super::{folder, new};

#[test]
fn a_line_that_is_not_well_written_shows_the_right_ones() {
    refuse_before_writing(&[
        ("shop --language", USAGE),
        ("shop --language php --fast", USAGE),
        ("shop --language php --docker --docker", USAGE),
        ("shop --language php --language php", USAGE),
        ("--language php", USAGE),
        ("../shop --language php", "cannot name a project"),
        ("7shop --language php", "cannot name a project"),
    ]);
}

#[test]
fn a_word_that_orbel_does_not_know_shows_those_that_it_knows() {
    refuse_before_writing(&[
        ("shop --language go", "these words: php."),
        (
            "shop --language php --database oracle",
            "sqlite, postgresql, mysql.",
        ),
        ("shop --language php --with redis,jobs", ADDITIONS),
        ("shop --language php --with redis,", ADDITIONS),
    ]);
}

#[test]
fn an_option_that_is_missing_is_given_before_anything_is_written() {
    refuse_before_writing(&[
        ("shop", "orbel new shop --language php"),
        (
            "shop --language php --with auth --docker",
            "--docker has nothing to run",
        ),
    ]);
}

const USAGE: &str = "Write one of these lines";
const ADDITIONS: &str = "redis, memcached, auth.";

fn refuse_before_writing(lines: &[(&str, &str)]) {
    let folder = folder();

    for (options, advice) in lines {
        let (code, answer) = new(&folder, options);

        assert_eq!(code, 2, "{options}: {answer}");
        assert!(answer.contains(advice), "{options}: {answer}");
    }
    assert!(!folder.path("shop").exists());
    assert!(!folder.path("composer.log").exists());
}

#[test]
fn never_touches_what_already_has_this_name() {
    let folder = folder();
    folder.write("shop/mine.txt", "mine");

    let (code, answer) = new(&folder, "shop --language php");

    assert_eq!(code, 1);
    assert!(answer.contains("shop already exists here"), "{answer}");
    assert_eq!(folder.read("shop/mine.txt"), "mine");
    assert!(!folder.path("composer.log").exists());
}

#[test]
fn asks_for_the_language_in_a_terminal() {
    let folder = folder();

    let screen = folder.screen_after_typing("go\n", "new shop");

    assert!(screen.contains("Which language?"), "{screen}");
    assert!(
        screen.contains("\"go\" does not go with --language"),
        "{screen}"
    );
    assert!(!folder.path("shop").exists());
}
