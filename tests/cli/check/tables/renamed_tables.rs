use crate::check::shop::assert_accepted;
use crate::check::tables::foreign_keys::{LINES, assert_refused, shop_with};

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

#[test]
fn keeps_each_foreign_key_when_two_databases_change_the_name_of_its_table() {
    let created = "CREATE TABLE old_lines (product_id INT, CONSTRAINT product FOREIGN KEY \
                   (product_id) REFERENCES products (id));";
    let renamed = "ALTER TABLE old_lines ADD CONSTRAINT gift FOREIGN KEY (gift_id) REFERENCES \
                   products (id); ALTER TABLE old_lines RENAME TO order_gift_lines;";

    assert_refused(
        &[
            ("1.sql", created),
            ("2.mysql.sql", renamed),
            ("2.postgresql.sql", renamed),
            (
                "3.sql",
                "ALTER TABLE order_gift_lines DROP CONSTRAINT gift;",
            ),
        ],
        "1.sql:1",
    );
}
