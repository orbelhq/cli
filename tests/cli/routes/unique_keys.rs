use serde_json::json;

use super::{list_of, project};

const TABLE: &str =
    "CREATE TABLE loans (book_id TEXT NOT NULL, day TEXT NOT NULL, returned_at TEXT);";
const KEY: &str = "CREATE UNIQUE INDEX book_already_lent ON loans (book_id);";
const ONE_ROW: &str = "Loans\n- one row only for each book_id (book_already_lent)\n";
const SENTENCE: &str = "Loans\n- refuses: This book is already lent. (book_already_lent)\n";

fn list_after(migrations: &[(&str, &str)]) -> String {
    let project = project(&json!({}));
    project.write(
        "src/Loans/Domain/Errors/BookAlreadyLent.php",
        "<?php\nnamespace App\\Loans\\Domain\\Errors;\nuse Orbel\\Domain\\Error\\Conflict;\n\
         final class BookAlreadyLent extends Conflict {\n\
         protected $message = 'This book is already lent.';\n}",
    );

    for (name, sql) in migrations {
        project.write(&format!("migrations/{name}"), sql);
    }

    list_of(&project)
}

#[test]
fn shows_the_columns_of_a_key_that_has_the_name_of_a_refusal() {
    assert_eq!(list_after(&[("1.sql", TABLE), ("2.sql", KEY)]), ONE_ROW);

    let pair = "CREATE UNIQUE INDEX book_already_lent ON loans (book_id, day)";
    assert_eq!(
        list_after(&[("1.sql", TABLE), ("2.sql", pair)]),
        "Loans\n- one row only for each pair of book_id and day (book_already_lent)\n"
    );
}

#[test]
fn shows_the_key_that_the_table_itself_declares() {
    for (name, key) in [
        ("1.sql", "CONSTRAINT book_already_lent UNIQUE (book_id)"),
        (
            "1.mysql.sql",
            "UNIQUE KEY `book_already_lent` (`book_id`), KEY day (day)",
        ),
    ] {
        let sql = format!("CREATE TABLE loans (book_id INT NOT NULL, day INT, {key});");

        assert_eq!(list_after(&[(name, &sql)]), ONE_ROW, "{name}");
    }
}

#[test]
fn shows_the_key_that_a_later_migration_adds_to_the_table() {
    let key = "ALTER TABLE loans ADD CONSTRAINT book_already_lent UNIQUE (book_id);";

    assert_eq!(list_after(&[("1.sql", TABLE), ("2.sql", key)]), ONE_ROW);
}

#[test]
fn keeps_the_key_after_a_change_that_does_not_touch_it() {
    let later = "ALTER TABLE loans ADD COLUMN note TEXT; CREATE INDEX by_day ON loans (day);
         ALTER TABLE loans ADD CONSTRAINT reader FOREIGN KEY (day) REFERENCES days (id);
         INSERT INTO loans (book_id) VALUES ('1'); UPDATE loans SET note = '';
         CREATE VIEW lent AS SELECT book_id FROM loans;
         -- The readers of the loans are kept elsewhere.
         DROP TABLE readers; /* loans */";

    assert_eq!(
        list_after(&[("1.sql", TABLE), ("2.sql", KEY), ("3.sql", later)]),
        ONE_ROW
    );
}

#[test]
fn keeps_the_sentence_when_two_rows_can_have_the_same_values() {
    for key in [
        "CREATE UNIQUE INDEX book_already_lent ON loans (book_id) WHERE returned_at IS NULL;",
        "CREATE UNIQUE INDEX book_already_lent ON loans (book_id) WHERE day GLOB '2*';",
        "CREATE UNIQUE INDEX book_already_lent ON loans \
         ((CASE WHEN returned_at IS NULL THEN book_id END));",
        "CREATE UNIQUE INDEX book_already_lent ON loans (book_id, returned_at);",
        "CREATE INDEX book_already_lent ON loans (book_id);",
        "CREATE UNIQUE INDEX book_already_lent ON unknown (book_id);",
    ] {
        assert_eq!(
            list_after(&[("1.sql", TABLE), ("2.sql", key)]),
            SENTENCE,
            "{key}"
        );
    }
}

#[test]
fn keeps_the_sentence_when_a_later_migration_can_change_the_key() {
    for later in [
        "DROP INDEX book_already_lent;",
        "DROP TABLE loans;",
        "ALTER INDEX book_already_lent RENAME TO other;",
        "ALTER TABLE loans DROP COLUMN book_id;",
        "ALTER TABLE loans RENAME COLUMN book_id TO copy_id;",
        "ALTER TABLE loans DROP KEY book_already_lent;",
        "ALTER TABLE loans ALTER COLUMN book_id DROP NOT NULL;",
        "RENAME TABLE loans TO lendings;",
        "ALTER TABLE loans ADD CONSTRAINT other UNIQUE USING INDEX book_already_lent;",
        "/*! DROP TABLE loans */;",
        "DROP TABLE 'loans';",
        "DO $$ BEGIN DROP INDEX book_already_lent; END $$;",
        "SET @s = 'ALTER TABLE loans DROP INDEX book_already_lent'; EXECUTE s;",
        "/* see /* the note */ DROP INDEX book_already_lent;",
    ] {
        assert_eq!(
            list_after(&[("1.sql", TABLE), ("2.sql", KEY), ("3.sql", later)]),
            SENTENCE,
            "{later}"
        );
    }
}

#[test]
fn keeps_the_sentence_when_two_databases_have_two_keys() {
    let partial = "CREATE UNIQUE INDEX book_already_lent ON loans (book_id) WHERE day GLOB '2*';";

    for (first, second) in [(partial, KEY), (KEY, partial)] {
        assert_eq!(
            list_after(&[
                ("1.sql", TABLE),
                ("2.postgresql.sql", first),
                ("2.sqlite.sql", second)
            ]),
            SENTENCE
        );
    }
}

#[test]
fn doubts_a_table_whose_name_has_several_words() {
    let table = TABLE.replace("loans", "\"book-loans\"");
    let key = KEY.replace("loans", "\"book-loans\"");
    let created = [("1.sql", table.as_str()), ("2.sql", key.as_str())];
    let dropped = ("3.sql", "DROP TABLE \"book-loans\";");

    assert_eq!(list_after(&created), ONE_ROW);
    assert_eq!(list_after(&[created[0], created[1], dropped]), SENTENCE);
}

#[test]
fn keeps_the_sentence_when_nobody_reads_the_key_to_its_end() {
    let key = "CREATE UNIQUE INDEX book_already_lent ON loans (book_id) TABLESPACE fast \
               WHERE returned_at IS NULL;";

    assert_eq!(
        list_after(&[("1.sql", TABLE), ("2.postgresql.sql", key)]),
        SENTENCE
    );
}

#[test]
fn keeps_the_sentence_when_a_column_can_be_empty_in_one_database() {
    let other = "CREATE TABLE loans (book_id TEXT);";

    for (first, second) in [(TABLE, other), (other, TABLE)] {
        assert_eq!(
            list_after(&[
                ("1.mysql.sql", first),
                ("1.sqlite.sql", second),
                ("2.sql", KEY)
            ]),
            SENTENCE
        );
    }
}

#[test]
fn keeps_the_sentence_when_two_tables_use_the_same_name() {
    let other = "CREATE TABLE fines (book_id TEXT NOT NULL, \
                 CONSTRAINT book_already_lent UNIQUE (book_id));";

    assert_eq!(
        list_after(&[("1.sql", TABLE), ("2.sql", KEY), ("3.sql", other)]),
        SENTENCE
    );
}
