use crate::check::shop::{assert_accepted, check};
use crate::check::tables::three_domains::{assert_answers, path, three_domains, write_class};
use crate::sandbox::Sandbox;

fn ask(shop: &Sandbox, domain: &str, sql: &str) {
    let read = format!("$this->reads->list(Answer::class, '{sql}', $ids);").repeat(2);
    write_class(shop, &path(domain, "SqlAnswerGateway"), &read);
}

fn answer(domain: &str, circle: &str) -> String {
    format!(
        "{}:2: two domains do not ask each other before they decide, {circle}. Let one of them \
         listen to an event of the other. (S14)",
        path(domain, "SqlAnswerGateway")
    )
}

#[test]
fn refuses_two_domains_that_ask_each_other() {
    let shop = three_domains();
    ask(&shop, "Orders", "FROM `products` WHERE id IN (?)");
    ask(
        &shop,
        "Products",
        "SELECT id FROM order_gift_lines [WHERE id = ?]",
    );

    assert_answers(
        &shop,
        &[
            answer("Orders", "Orders asks Products, which asks Orders"),
            answer("Products", "Products asks Orders, which asks Products"),
        ],
    );
}

#[test]
fn refuses_a_circle_through_a_third_domain_and_a_view() {
    let shop = three_domains();
    shop.write(
        "migrations/1.sql",
        "CREATE VIEW orders AS SELECT id FROM old_orders; DROP VIEW orders; \
         CREATE VIEW catalog AS SELECT id FROM products; \
         CREATE VIEW short_catalog AS SELECT id FROM catalog;",
    );
    ask(&shop, "Orders", "FROM short_catalog WHERE id IN (?)");
    ask(&shop, "Products", "FROM items WHERE id IN (?)");
    ask(&shop, "Stock", "FROM orders WHERE id IN (?)");

    assert_answers(
        &shop,
        &[
            answer(
                "Orders",
                "Orders asks Products, which asks Stock, which asks Orders",
            ),
            answer(
                "Products",
                "Products asks Stock, which asks Orders, which asks Products",
            ),
            answer(
                "Stock",
                "Stock asks Orders, which asks Products, which asks Stock",
            ),
        ],
    );
}

#[test]
fn lets_a_domain_ask_another_that_only_shows_its_table() {
    let shop = three_domains();
    ask(
        &shop,
        "Orders",
        "FROM products JOIN orders ON true WHERE id IN (?)",
    );
    ask(&shop, "Stock", "FROM products WHERE id IN (?)");
    write_class(
        &shop,
        &path("Products", "SqlProductQueries"),
        "$this->reads->list(Sold::class, 'FROM products LEFT JOIN orders ON true');",
    );

    assert_accepted(&shop);
}

#[test]
fn reads_two_views_that_name_each_other() {
    let shop = three_domains();
    shop.write(
        "migrations/1.sql",
        "CREATE VIEW one AS SELECT id FROM two; CREATE VIEW two AS SELECT id FROM one;",
    );
    ask(&shop, "Orders", "FROM one WHERE id IN (?)");

    assert_accepted(&shop);
}

#[test]
fn tells_a_table_from_the_name_that_a_query_declares() {
    let own = "WITH orders AS (SELECT id FROM products), sold AS (SELECT id FROM orders) \
               SELECT id FROM sold WHERE id IN (SELECT id FROM orders)";
    let recursive = "WITH RECURSIVE orders AS (SELECT id FROM products UNION SELECT id FROM \
                     orders) SELECT id FROM orders";
    for sql in [own, recursive] {
        let shop = three_domains();
        ask(&shop, "Orders", "FROM products WHERE id IN (?)");
        ask(&shop, "Products", sql);

        assert_accepted(&shop);
    }

    let shop = three_domains();
    ask(&shop, "Orders", "FROM products WHERE id IN (?)");
    ask(
        &shop,
        "Products",
        "WITH orders AS (SELECT id FROM orders) SELECT id FROM orders",
    );

    assert!(check(&shop).contains("Products asks Orders, which asks Products"));
}
