use crate::check::shop::{assert_accepted, check};
use crate::check::tables::three_domains::{path, three_domains, write_class};

const JOIN: &str = "FROM orders o JOIN products p ON p.id = o.product_id";

fn answers(name: &str, code: &str) -> String {
    let shop = three_domains();
    write_class(&shop, &path("Orders", name), code);

    check(&shop)
}

#[test]
fn reads_the_pieces_of_a_text_as_one() {
    let answers = answers(
        "SqlOrderQueries",
        "$sql = 'FROM orders o ' . ('JOIN products p ON p.id = o.product_id ' . 'WHERE o.id = ?');",
    );
    assert!(answers.contains("(S10)"), "{answers}");

    let shop = three_domains();
    write_class(
        &shop,
        &path("Orders", "SqlOrderQueries"),
        &format!("$sql = '{JOIN} ' . 'WHERE p.user_id = ?';"),
    );
    assert_accepted(&shop);
}

#[test]
fn does_not_judge_a_read_that_the_code_or_the_database_completes() {
    for code in [
        format!("$sql = '{JOIN} WHERE o.id = ? AND (' . implode(' OR ', $rights) . ')';"),
        format!("$sql = '{JOIN} WHERE o.id = ? ' . $right;"),
        format!("$sql = \"{JOIN} $right\";"),
        format!("$sql = sprintf('{JOIN} %s ORDER BY o.id', $right);"),
        format!("$sql = '{JOIN}'; $sql .= ' WHERE p.user_id = ?';"),
        format!("$a = '{JOIN}'; $b = self::A . ' LEFT JOIN items i ON true WHERE p.user_id = ?';"),
        format!("$sql = '{JOIN}'; $sql .= $filter->sql;"),
        format!("$sql = '{JOIN}'; $all = $sql . $this->onlyMine();"),
        format!("$sql = '{JOIN}'; $sql .= ' AND p.user_id = ?';"),
        format!("$sql = self::COLUMNS . ' {JOIN}' . $this->visible($id);"),
        format!("$sql = implode(' ', ['{JOIN}', 'WHERE p.user_id = ?']);"),
        format!("$sql = '{JOIN} \\'';"),
        format!("$sql = '{JOIN} WHERE p.user_id = ? AND o.note IS ?';"),
        "$sql = 'FROM orders o JOIN products p FORCE INDEX (a) ON true WHERE p.user_id = ?';"
            .to_owned(),
    ] {
        let shop = three_domains();
        write_class(&shop, &path("Orders", "SqlOrderQueries"), &code);

        assert_accepted(&shop);
    }
}

#[test]
fn judges_a_file_that_joins_other_texts() {
    let answers = answers(
        "SqlOrderQueries",
        &format!("$name = '%' . $name . '%'; $id = \"$id\"; $sql = '{JOIN}';"),
    );

    assert!(answers.contains("(S10)"), "{answers}");
}

#[test]
fn lets_a_repository_keep_a_right_in_a_constant() {
    let shop = three_domains();
    write_class(
        &shop,
        &path("Orders", "SqlDraftRepository"),
        "$allowed = 'SELECT id FROM products WHERE user_id = ?'; \
         $sql = 'FROM orders WHERE product_id IN (' . self::ALLOWED . ')';",
    );

    assert_accepted(&shop);
}

fn assert_finds(rule: &str, piece: &str) {
    let answers = answers(
        "SqlOrderCleaner",
        &format!("$sql = {piece} . 'AND id = ?';"),
    );

    assert_eq!(answers.lines().count(), 1, "{piece}: {answers}");
    assert!(answers.contains(rule), "{piece}: {answers}");
}

#[test]
fn still_finds_the_class_that_a_piece_holds() {
    for piece in [
        "\"DELETE FROM orders WHERE a = '{$this->f(\\App\\Products\\Domain\\Status::OPEN)}' \"",
        "'DELETE FROM orders WHERE kind = ' . '\\\\App\\\\Products\\\\Domain\\\\Product'",
    ] {
        assert_finds("(S4)", piece);
    }
}

#[test]
fn still_finds_the_table_of_another_domain() {
    for piece in [
        "\"DELETE FROM orders WHERE a = {$this->f('DELETE FROM products')} \"",
        "'DELETE FROM products ' . $this->condition",
        "'DELETE FROM products ' . 'WHERE (name ' . $like . ' ?)'",
        "'DELETE FROM products WHERE note = \\'' . $note",
        "'INSERT INTO products (id) VALUES (?) ON CONFLICT (' . $key . ') DO NOTHING '",
    ] {
        assert_finds("(S13)", piece);
    }
}
