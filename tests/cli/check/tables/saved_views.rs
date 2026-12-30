use crate::check::shop::{assert_accepted, check};
use crate::check::tables::three_domains::{assert_answers, path, three_domains, write_class};
use crate::sandbox::Sandbox;

fn shop_with_views() -> Sandbox {
    let shop = three_domains();
    shop.write(
        "migrations/1.sql",
        "CREATE VIEW product_catalog AS SELECT id, name FROM products;",
    );

    shop
}

#[test]
fn refuses_a_repository_that_saves_through_a_view() {
    for code in [
        "$this->database->save('product_catalog', $product);",
        "$this->database->remove('product_catalog', $product);",
        "$this->database->run('UPDATE product_catalog SET name = ? WHERE id = ?', $name, $id);",
    ] {
        let shop = shop_with_views();
        write_class(
            &shop,
            &path("Products", "SqlDraftRepository"),
            &code.repeat(2),
        );

        assert_answers(
            &shop,
            &[format!(
                "{}:2: a repository does not save through a view, product_catalog. \
                 Save its table, products. (S15)",
                path("Products", "SqlDraftRepository")
            )],
        );
    }
}

#[test]
fn gives_one_answer_for_the_view_of_another_domain() {
    let shop = shop_with_views();
    write_class(
        &shop,
        &path("Orders", "SqlDraftRepository"),
        "$this->database->save('product_catalog', $product);",
    );

    let answers = check(&shop);
    assert_eq!(answers.lines().count(), 1, "{answers}");
    assert!(answers.contains("(S13)"), "{answers}");
}

#[test]
fn looks_only_at_the_repositories() {
    let shop = shop_with_views();
    write_class(
        &shop,
        &path("Products", "SqlDraftCleaner"),
        "$this->database->run('DELETE FROM product_catalog');",
    );

    assert_accepted(&shop);
}

#[test]
fn lets_a_repository_read_a_view() {
    let shop = shop_with_views();
    write_class(
        &shop,
        &path("Products", "SqlDraftRepository"),
        "$this->database->list(Product::class, 'FROM product_catalog WHERE id = ?', $id);",
    );

    assert_accepted(&shop);
}

#[test]
fn names_each_table_behind_the_view_once() {
    let shop = three_domains();
    shop.write(
        "migrations/1.sql",
        "CREATE VIEW product_catalog AS SELECT p.id FROM products p JOIN products q ON true \
         JOIN product_prices r ON true; CREATE VIEW days AS SELECT 1 AS id;",
    );
    write_class(
        &shop,
        &path("Products", "SqlDraftRepository"),
        "$this->database->save('product_catalog', $product); $this->database->save('days', $day);",
    );

    let answers = check(&shop);
    assert_eq!(answers.lines().count(), 1, "{answers}");
    assert!(answers.contains("Save its table, "), "{answers}");
    assert_eq!(answers.matches("products").count(), 1, "{answers}");
}
