use crate::check::shop::{assert_accepted, check};
use crate::check::tables::three_domains::{assert_answers, three_domains};
use crate::sandbox::Sandbox;

const LINES: &str = "CREATE TABLE order_gift_lines (\n  product_id VARCHAR(36) NOT NULL";

fn shop_with(migrations: &[(&str, &str)]) -> Sandbox {
    let shop = three_domains();
    for (name, sql) in migrations {
        shop.write(&format!("migrations/{name}"), sql);
    }

    shop
}

fn assert_refused(migrations: &[(&str, &str)], place: &str) {
    let answer = "no foreign key goes from one domain to another, order_gift_lines to products. \
                  Keep the identifier in a simple column. (S13)";

    assert_answers(
        &shop_with(migrations),
        &[format!("migrations/{place}: {answer}")],
    );
}

#[test]
fn refuses_a_foreign_key_between_two_domains() {
    for (name, end) in [
        ("1.sql", " REFERENCES products (id)\n);"),
        ("1.sql", " REFERENCES \"Products\"\n);"),
        ("postgresql/1.sql", " REFERENCES products (id)\n);"),
        ("1.mysql.sql", " REFERENCES `products` (id)\n);"),
    ] {
        assert_refused(&[(name, &format!("{LINES}{end}"))], &format!("{name}:2"));
    }

    let of_table = format!("{LINES},\n  FOREIGN KEY (product_id) REFERENCES products (id)\n);");
    assert_refused(&[("1.sql", &of_table)], "1.sql:3");
}

#[test]
fn refuses_a_foreign_key_that_a_later_migration_adds() {
    for change in [
        "ADD FOREIGN KEY (product_id) REFERENCES products (id);",
        "ADD COLUMN other_id VARCHAR(36) REFERENCES products (id);",
    ] {
        let change = format!("ALTER TABLE order_gift_lines {change}");
        assert_refused(
            &[("1.sql", &format!("{LINES});")), ("2.sql", &change)],
            "2.sql:1",
        );
    }
}

#[test]
fn accepts_a_foreign_key_that_a_later_migration_removes() {
    let created = format!("{LINES} CONSTRAINT product REFERENCES products (id)\n);");
    for (first, second) in [
        (
            &created,
            "ALTER TABLE order_gift_lines DROP CONSTRAINT product;",
        ),
        (
            &created,
            "ALTER TABLE order_gift_lines DROP COLUMN product_id;",
        ),
        (&created, "DROP TABLE order_gift_lines;"),
        (
            &created,
            "CREATE TABLE new_lines (product_id VARCHAR(36)); DROP TABLE order_gift_lines; \
             ALTER TABLE new_lines RENAME TO order_gift_lines;",
        ),
    ] {
        assert_accepted(&shop_with(&[("1.sql", first), ("2.sql", second)]));
    }
}

#[test]
fn accepts_a_foreign_key_that_is_removed_under_another_name() {
    let created = format!("{LINES} CONSTRAINT product REFERENCES products (id)\n);");
    for (name, change) in [
        ("2.sql", "RENAME COLUMN product_id TO item_id"),
        ("2.mysql.sql", "CHANGE COLUMN product_id item_id INT"),
        ("2.postgresql.sql", "RENAME CONSTRAINT product TO item_id"),
    ] {
        let kind = if name == "2.postgresql.sql" {
            "CONSTRAINT"
        } else {
            "COLUMN"
        };
        let changed = format!(
            "ALTER TABLE order_gift_lines {change}; ALTER TABLE order_gift_lines DROP {kind} \
             item_id;"
        );

        assert_accepted(&shop_with(&[("1.sql", &created), (name, &changed)]));
    }
}

#[test]
fn accepts_a_foreign_key_that_is_removed_by_the_name_of_its_database() {
    let created = format!("{LINES} REFERENCES products (id)\n);");
    assert_accepted(&shop_with(&[
        ("1.sql", &created),
        (
            "2.postgresql.sql",
            "ALTER TABLE order_gift_lines DROP CONSTRAINT order_gift_lines_product_id_fkey;",
        ),
    ]));

    let created =
        format!("{LINES}, CONSTRAINT product FOREIGN KEY (product_id) REFERENCES products (id));");
    assert_accepted(&shop_with(&[
        ("1.sql", &created),
        (
            "2.mysql.sql",
            "ALTER TABLE order_gift_lines DROP FOREIGN KEY product;",
        ),
    ]));
}

#[test]
fn follows_a_table_that_changes_its_name() {
    let created = "CREATE TABLE old_lines (id INT REFERENCES old_products (id));";
    for renamed in [
        "ALTER TABLE old_lines RENAME TO order_gift_lines; \
         ALTER TABLE old_products RENAME TO products;",
        "RENAME TABLE old_lines TO order_gift_lines, old_products TO products;",
    ] {
        assert_refused(
            &[("1.mysql.sql", created), ("2.mysql.sql", renamed)],
            "1.mysql.sql:1",
        );
    }
}

#[test]
fn lets_a_domain_link_its_own_tables() {
    assert_accepted(&shop_with(&[(
        "1.sql",
        "CREATE TABLE order_gift_lines (id INT REFERENCES orders (id)); \
         ALTER TABLE order_gift_lines ADD note_id INT REFERENCES notes (id); \
         CREATE TABLE sale_totals (product_id VARCHAR(36) REFERENCES products (id)); \
         CREATE TABLE notes (order_id VARCHAR(36));",
    )]));
}

#[test]
fn reads_what_follows_a_statement_of_one_database() {
    let created = format!(
        "PRAGMA foreign_keys = OFF;\nLOCK TABLES orders WRITE;;\n\
         {LINES} REFERENCES products (id)\n);"
    );

    assert_refused(&[("1.sql", &created)], "1.sql:4");
}

#[test]
fn knows_the_table_of_a_list_by_its_aggregate() {
    let created = format!("{LINES} REFERENCES products (id)\n);");
    let shop = shop_with(&[("1.sql", &created)]);
    shop.write(
        "src/Products/Application/Order.php",
        "<?php namespace App\\Products\\Application; final class Order extends \
         \\Orbel\\Application\\View { #[\\Orbel\\Domain\\ListOf(Gift::class)] public array \
         $giftLines; }",
    );

    assert!(check(&shop).contains("order_gift_lines to products"));
}

#[test]
fn keeps_the_name_that_postgresql_gave_before_the_table_changed_its_own() {
    assert_accepted(&shop_with(&[
        (
            "1.sql",
            "CREATE TABLE lines (product_id INT REFERENCES products (id)); \
             ALTER TABLE lines RENAME TO order_gift_lines;",
        ),
        (
            "2.sql",
            "ALTER TABLE order_gift_lines DROP CONSTRAINT lines_product_id_fkey;",
        ),
    ]));
}

#[test]
fn reads_the_comments_and_the_texts_of_mysql() {
    for name in ["1.mysql.sql", "mysql/1.sql"] {
        for first in ["# don't", "INSERT INTO notes VALUES ('it\\'s');"] {
            let created = format!("{first}\n{LINES} REFERENCES products (id)\n);");

            assert_refused(&[(name, &created)], &format!("{name}:3"));
        }
    }
}

#[test]
fn follows_a_name_that_two_databases_change_in_their_own_file() {
    assert_refused(
        &[
            (
                "1.sql",
                "CREATE TABLE old_lines (product_id INT REFERENCES products (id));",
            ),
            ("2.mysql.sql", "RENAME TABLE old_lines TO order_gift_lines;"),
            (
                "2.postgresql.sql",
                "ALTER TABLE old_lines RENAME TO order_gift_lines;",
            ),
        ],
        "1.sql:1",
    );
    assert_refused(
        &[(
            "1.mysql.sql",
            "ALTER TABLE old_lines RENAME TO order_gift_lines, \
             ADD FOREIGN KEY (product_id) REFERENCES products (id);",
        )],
        "1.mysql.sql:1",
    );
}

#[test]
fn accepts_a_foreign_key_that_is_gone_after_two_databases_changed_the_name_of_its_table() {
    let renamed = "CREATE TABLE old_lines (product_id INT, CONSTRAINT product FOREIGN KEY \
                   (product_id) REFERENCES products (id)); \
                   ALTER TABLE old_lines RENAME TO order_gift_lines; \
                   CREATE VIEW old_lines AS SELECT product_id FROM order_gift_lines;";

    assert_accepted(&shop_with(&[
        ("1.mysql.sql", renamed),
        ("1.postgresql.sql", renamed),
        (
            "2.sql",
            "ALTER TABLE order_gift_lines DROP CONSTRAINT product;",
        ),
    ]));
}
