use crate::check::shop::assert_accepted;
use crate::check::tables::three_domains::{assert_answers, path, three_domains, write_class};

const EVENT: &str = "Raise an event that Products listens to. (S13)";

#[test]
fn refuses_a_table_that_two_domains_save() {
    for method in ["save", "remove", "Save"] {
        let shop = three_domains();
        write_class(
            &shop,
            &path("Stock", "SqlProductRepository"),
            &format!("$this->database->{method}('Products', $product);"),
        );
        let answer = "two domains save the table products, Products and Stock. Keep one, and let \
                      the other raise an event that it listens to. (S13)";

        assert_answers(
            &shop,
            &[
                format!("{}:2: {answer}", path("Products", "SqlProductRepository")),
                format!("{}:2: {answer}", path("Stock", "SqlProductRepository")),
            ],
        );
    }
}

#[test]
fn lets_a_domain_save_its_table_in_two_places() {
    let shop = three_domains();
    write_class(
        &shop,
        &path("Orders", "SqlOldOrderRepository"),
        "$this->database->remove('orders', $order); $this->drafts->save('products', $draft);",
    );

    assert_accepted(&shop);
}

#[test]
fn refuses_a_change_in_the_table_of_another_domain() {
    for sql in [
        "UPDATE products SET stock = stock - ? WHERE id = ?",
        "UPDATE \"Products\" SET stock = ? [WHERE id = ?]",
        "INSERT INTO products (id) VALUES (?)",
        "DELETE FROM products WHERE id = ?",
        "TRUNCATE TABLE products",
        "TRUNCATE `products`",
        "WITH old AS (SELECT id FROM orders) DELETE FROM products WHERE id IN (SELECT id FROM old)",
    ] {
        let shop = three_domains();
        write_class(
            &shop,
            &path("Orders", "SqlSaleRepository"),
            &format!("$this->connection->execute('{sql}', $id);"),
        );
        let file = path("Orders", "SqlSaleRepository");
        let answer = "a domain does not change the table of another one, products of Products.";

        assert_answers(&shop, &[format!("{file}:2: {answer} {EVENT}")]);
    }
}

#[test]
fn refuses_a_change_through_the_view_of_another_domain() {
    for views in [
        "CREATE VIEW catalog AS SELECT id, name FROM products;",
        "CREATE VIEW catalog AS SELECT id FROM articles; ALTER TABLE articles RENAME TO products;",
        "CREATE VIEW articles AS SELECT id FROM products; ALTER TABLE articles RENAME TO catalog;",
    ] {
        let shop = three_domains();
        shop.write("migrations/1.sql", views);
        let file = path("Orders", "SqlSaleRepository");
        let change = "$this->connection->execute('UPDATE catalog SET name = ?', $name);";
        write_class(&shop, &file, change);
        let answer = "a domain does not change the table of another one, catalog of Products.";

        assert_answers(&shop, &[format!("{file}:2: {answer} {EVENT}")]);
    }
}

#[test]
fn lets_a_table_take_the_name_of_a_view_that_is_gone() {
    for kind in ["VIEW", "MATERIALIZED VIEW"] {
        let shop = three_domains();
        shop.write(
            "migrations/1.sql",
            &format!("CREATE {kind} totals AS SELECT id FROM products; DROP {kind} totals;"),
        );
        let file = path("Orders", "SqlTotalRepository");
        write_class(&shop, &file, "$this->database->save('totals', $total);");

        assert_accepted(&shop);
    }
}

#[test]
fn lets_a_domain_change_its_tables_and_read_the_others() {
    let shop = three_domains();
    write_class(
        &shop,
        &path("Orders", "SqlSaleRepository"),
        "$this->connection->execute('UPDATE orders SET paid = ? WHERE id = ?', $id); \
         $this->connection->execute('DELETE FROM order_gift_lines WHERE order_id = ?', $id); \
         $this->connection->execute('UPDATE sale_totals SET total = ?', $total);",
    );
    write_class(
        &shop,
        &path("Orders", "SqlOrderListQueries"),
        "$this->reads->list(Line::class, 'FROM orders o LEFT JOIN products p ON p.id = o.id');",
    );

    assert_accepted(&shop);
}

#[test]
fn says_once_that_a_file_changes_the_table_of_another_domain() {
    let shop = three_domains();
    let change = "$this->connection->execute('DELETE FROM products WHERE id = ?', $id);";
    let file = path("Orders", "SqlSaleRepository");
    write_class(&shop, &file, &change.repeat(2));
    let answer = "a domain does not change the table of another one, products of Products.";

    assert_answers(&shop, &[format!("{file}:2: {answer} {EVENT}")]);
}

#[test]
fn lets_a_sentence_name_the_table_of_another_domain() {
    let shop = three_domains();
    shop.write(
        "src/Orders/Domain/Permission.php",
        "<?php namespace App\\Orders\\Domain; enum Permission: string { \
         case Delete = 'delete products'; case Empty = 'Truncate products'; }",
    );

    assert_accepted(&shop);
}

#[test]
fn refuses_a_table_saved_through_the_view_of_another_domain() {
    let shop = three_domains();
    shop.write(
        "migrations/1.sql",
        "CREATE VIEW catalog AS SELECT id FROM products;",
    );
    let file = path("Orders", "SqlCatalogRepository");
    write_class(&shop, &file, "$this->database->save('catalog', $product);");
    let answer = "two domains save the table catalog, Orders and Products. Keep one, and let the \
                  other raise an event that it listens to. (S13)";

    assert_answers(&shop, &[format!("{file}:2: {answer}")]);
}

#[test]
fn keeps_the_owner_of_a_table_that_leaves_a_view_under_its_old_name() {
    let shop = three_domains();
    for database in ["mysql", "postgresql"] {
        shop.write(
            &format!("migrations/2.{database}.sql"),
            "ALTER TABLE articles RENAME TO products; \
             CREATE VIEW articles AS SELECT id FROM products;",
        );
    }
    let file = path("Orders", "SqlSaleRepository");
    let change = "$this->connection->execute('UPDATE products SET name = ?', $name);";
    write_class(&shop, &file, change);
    let answer = "a domain does not change the table of another one, products of Products.";

    assert_answers(&shop, &[format!("{file}:2: {answer} {EVENT}")]);
}
