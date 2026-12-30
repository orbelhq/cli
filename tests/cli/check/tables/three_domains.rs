use crate::check::shop::{check, shop};
use crate::sandbox::Sandbox;

/// Orders, Products and Stock, which each save their own table.
pub(crate) fn three_domains() -> Sandbox {
    let shop = shop();
    for (domain, aggregate, table) in [
        ("Orders", "Order", "orders"),
        ("Products", "Product", "products"),
        ("Stock", "Item", "items"),
    ] {
        let save = format!("$this->database->save('{table}', $saved);");
        write_class(
            &shop,
            &path(domain, &format!("Sql{aggregate}Repository")),
            &save,
        );
    }
    shop.write(
        "src/Orders/Domain/Order.php",
        "<?php namespace App\\Orders\\Domain; use Orbel\\Domain\\ListOf; \
         final class Order extends \\Orbel\\Domain\\AggregateRoot { \
         public function __construct(#[ListOf(Line::class)] public array $giftLines) {} }",
    );

    shop
}

/// A class of `Infrastructure/`, whose code starts at the second line.
pub(crate) fn write_class(shop: &Sandbox, path: &str, code: &str) {
    let class = path
        .trim_start_matches("src/")
        .trim_end_matches(".php")
        .replace('/', "\\");
    let (namespace, name) = class.rsplit_once('\\').unwrap();
    let database = if name.ends_with("Queries") {
        "Reads"
    } else {
        "Database"
    };
    shop.write(
        path,
        &format!(
            "<?php namespace App\\{namespace}; final class {name} {{ public function \
             __construct(private \\Orbel\\Persistence\\{database} $database, private Drafts \
             $drafts) {{}} public function run() {{\n{code}\n}} }}"
        ),
    );
}

pub(crate) fn path(domain: &str, name: &str) -> String {
    format!("src/{domain}/Infrastructure/{name}.php")
}

pub(crate) fn assert_answers(shop: &Sandbox, answers: &[String]) {
    assert_eq!(check(shop).lines().collect::<Vec<_>>(), answers);
}
