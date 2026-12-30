use crate::check::shop::assert_accepted;
use crate::check::tables::three_domains::{assert_answers, path, three_domains, write_class};
use crate::sandbox::Sandbox;

fn read(shop: &Sandbox, name: &str, sql: &str) {
    write_class(
        shop,
        &path("Orders", name),
        &format!("$this->reads->list(Any::class, '{sql}', $id);").repeat(2),
    );
}

#[test]
fn refuses_a_join_that_loses_a_line_when_another_domain_removes_its_own() {
    for sql in [
        "SELECT o.id FROM orders o JOIN products p ON p.id = o.product_id",
        "FROM orders o INNER JOIN products p ON p.id = o.product_id WHERE o.customer_id = ?",
        "FROM orders o STRAIGHT_JOIN products p ON true WHERE o.customer_id = ?",
        "FROM orders o CROSS JOIN products p WHERE o.customer_id = ?",
        "FROM orders o RIGHT JOIN products p ON p.id = o.product_id WHERE o.customer_id = ?",
        "FROM orders o, products p WHERE p.id = o.product_id AND o.customer_id = ?",
        "FROM products p JOIN orders o ON p.id = o.product_id WHERE o.customer_id = ?",
        "FROM products p, orders o WHERE p.id = o.product_id AND o.customer_id = ?",
        "FROM orders o JOIN products p ON p.id = o.product_id AND p.user_id = ? WHERE o.id = ?",
        "FROM orders o JOIN (SELECT id FROM products) p ON p.id = o.product_id",
        "FROM orders o JOIN products ON true WHERE o.id IN (SELECT id FROM order_gift_lines)",
        "FROM orders o LEFT JOIN items i ON i.id = o.item_id JOIN products ON true",
    ] {
        let shop = three_domains();
        read(&shop, "SqlOrderQueries", sql);

        assert_answers(
            &shop,
            &[format!(
                "{}:2: a read keeps its lines when another domain removes its own, and products \
                 of Products is joined without LEFT. If it checks a right, name it in \
                 WHERE. Otherwise, write LEFT JOIN products. (S10)",
                path("Orders", "SqlOrderQueries")
            )],
        );
    }
}

#[test]
fn accepts_the_joins_that_keep_the_lines_or_check_a_right() {
    for sql in [
        "FROM orders o LEFT JOIN products p ON p.id = o.product_id",
        "FROM orders o LEFT OUTER JOIN products p ON p.id = o.product_id",
        "FROM orders o JOIN order_gift_lines l ON l.order_id = o.id",
        "FROM orders o JOIN products p ON p.id = o.product_id WHERE p.seller_id = ?",
        "FROM orders JOIN products ON products.id = product_id WHERE seller_id = ?",
        "FROM orders o JOIN products p ON p.id = o.product_id WHERE p.user_id = o.user_id",
        "FROM orders o, products p WHERE p.id = o.product_id AND p.user_id = ?",
        "FROM orders JOIN products ON true WHERE orders.id IN (SELECT 1) AND user_id = ?",
        "FROM orders o JOIN products p ON true WHERE MATCH(p.name) AGAINST (? IN BOOLEAN MODE)",
        "WITH own AS (SELECT o.id, p.user_id FROM orders o JOIN products p ON true) \
         SELECT id FROM own WHERE user_id = ?",
        "FROM orders o LEFT JOIN (items i JOIN products p ON p.id = i.product_id) ON true",
        "FROM products p LEFT JOIN orders o ON p.id = o.product_id",
        "FROM products p RIGHT JOIN orders o ON p.id = o.product_id",
        "FROM products p JOIN tags t ON p.id = t.product_id",
        "FROM orders o JOIN (SELECT id FROM products WHERE user_id = ?) p ON p.id = o.product_id",
        "FROM products p JOIN product_catalog c ON c.id = p.id",
        "WITH products AS (SELECT id FROM orders) SELECT o.id FROM orders o JOIN products ON true",
        "FROM orders o JOIN countries c ON c.id = o.country_id",
    ] {
        let shop = three_domains();
        shop.write(
            "migrations/1.sql",
            "CREATE VIEW product_catalog AS SELECT id FROM products;",
        );
        read(&shop, "SqlOrderQueries", sql);

        assert_accepted(&shop);
    }
}

#[test]
fn refuses_a_repository_that_reads_the_table_of_another_domain() {
    for sql in [
        "FROM products WHERE id = ?",
        "SELECT o.id, p.name FROM orders o LEFT JOIN products p ON true WHERE o.id = ?",
        "SELECT id, (SELECT name FROM products LIMIT 1) AS name FROM orders",
        "INSERT INTO orders (id) SELECT id FROM products",
        "UPDATE orders SET name = p.name FROM products p WHERE p.id = orders.product_id",
    ] {
        let shop = three_domains();
        read(&shop, "SqlDraftRepository", sql);

        assert_answers(
            &shop,
            &[format!(
                "{}:2: a repository reads the table of another domain only in WHERE, to check \
                 a right, products of Products. Read it in Queries to show it, or in a Gateway \
                 before a decision. (S10)",
                path("Orders", "SqlDraftRepository")
            )],
        );
    }
}

#[test]
fn lets_a_repository_check_a_right_in_the_table_of_another_domain() {
    for sql in [
        "FROM orders WHERE id = ? AND shop_id IN (SELECT shop_id FROM products WHERE user_id = ?)",
        "SELECT o.id FROM orders o JOIN products p ON p.id = o.product_id WHERE p.user_id = ?",
        "SELECT o.id FROM products p JOIN orders o ON p.id = o.product_id WHERE p.user_id = ?",
        "WITH allowed AS (SELECT id FROM products WHERE user_id = ?) SELECT id FROM orders \
         WHERE product_id IN (SELECT id FROM allowed)",
        "FROM orders o JOIN (SELECT id FROM products WHERE user_id = ?) p ON p.id = o.product_id",
        "WITH allowed AS ((SELECT id FROM products WHERE user_id = ?) UNION (SELECT id FROM \
         items WHERE user_id = ?)) SELECT id FROM orders \
         WHERE product_id IN (SELECT id FROM allowed)",
        "WITH allowed AS (SELECT id FROM products WHERE user_id = ?) SELECT o.id FROM orders o \
         JOIN allowed a ON true",
        "WITH one AS (SELECT id FROM products), two AS (SELECT id FROM one) SELECT id \
         FROM orders WHERE product_id IN (SELECT id FROM two)",
        "WITH named AS (SELECT id, user_id FROM products) SELECT id FROM orders \
         WHERE product_id IN (SELECT id FROM named WHERE user_id = ?)",
        "INSERT INTO orders (id) VALUES (?) ON CONFLICT (id) DO UPDATE SET name = ? \
         WHERE orders.product_id IN (SELECT id FROM products WHERE user_id = ?)",
        "DELETE FROM orders WHERE id = ? AND EXISTS (SELECT 1 FROM products WHERE user_id = ?)",
        "DELETE FROM orders USING products p WHERE p.user_id = ?",
        "UPDATE orders SET name = ? WHERE shop_id IN (SELECT shop_id FROM products)",
        "UPDATE orders SET name = ? FROM products p WHERE p.user_id = ?",
    ] {
        let shop = three_domains();
        read(&shop, "SqlDraftRepository", sql);

        assert_accepted(&shop);
    }
}
