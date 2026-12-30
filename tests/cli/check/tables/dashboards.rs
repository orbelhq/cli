use crate::check::shop::{assert_accepted, check};
use crate::check::tables::three_domains::{three_domains, write_class};

const DASHBOARD: &str = "src/Dashboards/Infrastructure/SqlDashboardQueries.php";

/// This domain saves no table, so the first one gives its lines.
#[test]
fn lets_a_domain_without_a_table_read_the_lines_of_another() {
    for sql in [
        "SELECT o.id FROM orders o JOIN products p ON p.id = o.product_id WHERE p.user_id = ?",
        "SELECT o.id FROM orders o LEFT JOIN products p ON p.id = o.product_id",
        "SELECT o.id FROM products p RIGHT JOIN orders o ON p.id = o.product_id",
    ] {
        let shop = three_domains();
        write_class(&shop, DASHBOARD, &format!("$sql = '{sql}';"));

        assert_accepted(&shop);
    }
}

#[test]
fn refuses_that_a_third_domain_removes_these_lines() {
    let shop = three_domains();
    write_class(
        &shop,
        DASHBOARD,
        "$sql = 'SELECT o.id FROM orders o JOIN products p ON p.id = o.product_id';",
    );

    let answers = check(&shop);
    assert_eq!(answers.lines().count(), 1, "{answers}");
    assert!(answers.contains("write LEFT JOIN products"), "{answers}");
}
