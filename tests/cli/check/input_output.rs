use crate::check::shop::{
    ACTION, ENTITY, REPOSITORY, action, assert_accepted, assert_refused, entity, shop,
};

#[test]
fn keeps_input_and_output_out_of_the_business() {
    for (code, name) in [
        ("curl_init('https://a.b');", "curl_init"),
        ("$read = file_get_contents(...);", "file_get_contents"),
        ("fopen('/tmp/a', 'r');", "fopen"),
        ("copy('a', 'b');", "copy"),
        ("new \\SplFileObject('a');", "SplFileObject"),
        ("include 'other.php';", "cannot use include."),
        ("$files = `ls`;", "shell_exec"),
        ("filter_input(INPUT_GET, 'name');", "filter_input"),
        ("is_file('a');", "is_file"),
        ("dir('a');", "dir"),
        ("getenv('HOME');", "getenv"),
        ("$name = $_GET['name'];", "$_GET"),
        ("$time = $_SERVER['REQUEST_TIME'];", "$_SERVER"),
        ("header('X-A: b');", "header"),
        ("setcookie('a');", "setcookie"),
        ("session_start();", "session_start"),
        ("gethostbyname('a.b');", "gethostbyname"),
        ("error_log('a');", "error_log"),
    ] {
        assert_refused(ENTITY, &entity("", code), &[name, "(S3)"]);
        assert_refused(ACTION, &action("", code), &[name, "(S3)"]);
    }
}

#[test]
fn finds_a_function_behind_its_alias() {
    let content = entity("use function curl_init as start;", "start('https://a.b');");

    assert_refused(ENTITY, &content, &["curl_init", "(S3)"]);
}

#[test]
fn accepts_what_stays_in_the_memory_of_the_program() {
    let shop = shop();
    for code in [
        "$csv = fopen('php://temp', 'w+'); fputcsv($csv, ['a']); rewind($csv);",
        "$lines = array_filter(explode(',', 'a,b'));",
        "$valid = filter_var('1', FILTER_VALIDATE_INT);",
        "try {} catch (\\Random\\RandomException) {}",
        "$price = new \\BcMath\\Number('1.5');",
        "$folder = dirname('a/b'); $stay = basename('a/b');",
        "throw new \\Exception('a');",
    ] {
        shop.write(ACTION, &action("", code));
        assert_accepted(&shop);
    }
}

#[test]
fn lets_the_infrastructure_reach_the_outside() {
    let shop = shop();
    shop.write(
        REPOSITORY,
        "<?php namespace App\\Orders\\Infrastructure; final class SqlOrderRepository { public function find() { return [file_get_contents('a'), new \\PDO('sqlite:a')]; } }",
    );

    assert_accepted(&shop);
}

#[test]
fn keeps_sql_in_the_infrastructure() {
    for code in [
        "$sql = 'UPDATE orders SET status = 1';",
        "$sql = \"DELETE FROM orders WHERE id = $id\";",
        "$sql = <<<SQL\n    SELECT id\n    FROM orders\n    SQL;",
        "$sql = <<<'SQL'\n    INSERT INTO orders (id) VALUES (1)\n    SQL;",
        "$sql = 'INSERT IGNORE INTO orders (id) VALUES (1)';",
        "$sql = '(SELECT id FROM orders) UNION (SELECT id FROM carts)';",
        "$sql = 'FROM orders ORDER BY id';",
        "$sql = 'TRUNCATE orders';",
        "$sql = 'CREATE INDEX orders_status ON orders (status)';",
    ] {
        assert_refused(ACTION, &action("", code), &["SQL", "(S3)"]);
    }
}

#[test]
fn accepts_a_sentence_that_begins_like_sql() {
    let shop = shop();
    for text in [
        "Select an item from the list, or UPDATE it.",
        "SELECT ONE ITEM FROM THE LIST",
        "DELETE the order, then try again.",
        "FROM Paris to Dakar",
    ] {
        shop.write(ACTION, &action("", &format!("$text = '{text}';")));
        assert_accepted(&shop);
    }
}
