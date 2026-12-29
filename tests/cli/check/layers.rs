use crate::check::shop::{
    ACTION, ENTITY, QUERIES, ROUTES, action, assert_accepted, assert_refused, entity, queries,
    refusals, routes, shop,
};

fn assert_keeps_out_of_the_domain(import: &str, code: &str, name: &str) {
    let refusals = refusals(ENTITY, &entity(import, code));

    assert!(
        refusals.contains(name) && refusals.contains("(S3)"),
        "no {name} in: {refusals}"
    );
}

#[test]
fn refuses_what_the_domain_imports() {
    for (import, name) in [
        ("use Orbel\\Http\\Http;", "Orbel\\Http\\Http"),
        (
            "use Orbel\\Observability\\Log;",
            "Orbel\\Observability\\Log",
        ),
        (
            "use Orbel\\{Persistence\\Reads as R, Domain\\ListOf};",
            "Orbel\\Persistence\\Reads",
        ),
        ("use Orbel\\Domain\\Uuid7;", "Orbel\\Domain\\Uuid7"),
        ("use Ramsey\\Uuid\\Uuid;", "Ramsey\\Uuid\\Uuid"),
    ] {
        assert_keeps_out_of_the_domain(import, "", name);
    }
}

#[test]
fn refuses_what_the_domain_names_without_importing_it() {
    for (code, name) in [
        (
            "\\Orbel\\Observability\\Log::info('a', 'b');",
            "Orbel\\Observability\\Log",
        ),
        (
            "\\App\\Orders\\Infrastructure\\SqlOrderRepository::class;",
            "SqlOrderRepository",
        ),
        (
            "$class = 'App\\Orders\\Infrastructure\\SqlOrderRepository';",
            "SqlOrderRepository",
        ),
        ("\\App\\Orders\\Application\\ShipOrder::class;", "ShipOrder"),
        ("new class extends \\PDO {};", "PDO"),
    ] {
        assert_keeps_out_of_the_domain("", code, name);
    }
}

#[test]
fn refuses_a_function_that_leaves_the_program() {
    for (import, code, name) in [
        ("", "curl_init('https://a.b');", "curl_init"),
        (
            "use function curl_init as start;",
            "start('https://a.b');",
            "curl_init",
        ),
        ("", "$read = file_get_contents(...);", "file_get_contents"),
        ("", "$files = `ls`;", "shell_exec"),
    ] {
        assert_keeps_out_of_the_domain(import, code, name);
    }
}

#[test]
fn keeps_http_sql_and_settings_out_of_the_application() {
    for (import, code, name) in [
        (
            "use Orbel\\Http\\Http;",
            "Http::get('https://a.b');",
            "Orbel\\Http\\Http",
        ),
        ("", "\\Orbel\\Http\\Http::fake();", "Orbel\\Http\\Http"),
        (
            "use Orbel\\Persistence\\Database;",
            "",
            "Orbel\\Persistence\\Database",
        ),
        (
            "use Orbel\\Config\\Settings;",
            "",
            "Orbel\\Config\\Settings",
        ),
        (
            "use App\\Orders\\Infrastructure\\SqlOrderRepository;",
            "",
            "SqlOrderRepository",
        ),
        ("use Stripe\\StripeClient;", "", "Stripe\\StripeClient"),
    ] {
        assert_refused(ACTION, &action(import, code), &[name, "(S3)"]);
    }
}

#[test]
fn accepts_the_words_that_the_kernel_gives_to_an_action() {
    let shop = shop();
    let import = "use Orbel\\Action\\{Page, UnitOfWork, View};\nuse Orbel\\Files\\Files;\n\
        use Orbel\\Notifications\\SmsMessage;\nuse Orbel\\Number\\Number;\n\
        use Orbel\\Observability\\Log;\nuse Orbel\\Security\\Accounts;\nuse Orbel\\Validation\\Length;";
    shop.write(
        ACTION,
        &action(import, "Log::info('order.cancelled', 'Order cancelled');"),
    );

    assert_accepted(&shop);
}

#[test]
fn lets_an_action_open_a_session_after_its_own_proof() {
    let shop = shop();
    let import = "use Orbel\\Security\\{NewSession, NextStep, SignIns, Way};";
    shop.write(ACTION, &action(import, "new Way('badge');"));

    assert_accepted(&shop);
}

#[test]
fn keeps_sql_text_in_the_infrastructure() {
    for code in [
        "$sql = 'UPDATE orders SET status = 1';",
        "$sql = \"DELETE FROM orders WHERE id = $id\";",
        "$sql = <<<SQL\n    SELECT id\n    FROM orders\n    SQL;",
        "$sql = <<<'SQL'\n    INSERT INTO orders (id) VALUES (1)\n    SQL;",
    ] {
        assert_refused(ACTION, &action("", code), &["SQL", "(S3)"]);
    }
}

#[test]
fn accepts_a_sentence_that_begins_like_sql() {
    let shop = shop();
    shop.write(
        ACTION,
        &action("", "$text = 'Select an item from the list, or UPDATE it.';"),
    );

    assert_accepted(&shop);
}

#[test]
fn keeps_the_infrastructure_out_of_the_api() {
    for (import, name) in [
        (
            "use Orbel\\Persistence\\Reads;",
            "Orbel\\Persistence\\Reads",
        ),
        (
            "use App\\Orders\\Infrastructure\\SqlOrderQueries;",
            "SqlOrderQueries",
        ),
        ("use Stripe\\StripeClient;", "Stripe\\StripeClient"),
    ] {
        assert_refused(ROUTES, &routes(import), &[name, "(S3)"]);
    }
}

#[test]
fn keeps_the_api_out_of_the_infrastructure() {
    let content = queries("return \\App\\Orders\\Api\\OrderRoutes::class;");

    assert_refused(
        QUERIES,
        &content,
        &["App\\Orders\\Api\\OrderRoutes", "(S3)"],
    );
}

#[test]
fn lets_the_channels_name_their_providers() {
    let shop = shop();
    shop.write(
        "src/Notifications/Infrastructure/OrangeSms.php",
        "<?php namespace App\\Notifications\\Infrastructure; final class OrangeSms implements \\Orbel\\Notifications\\SmsProvider {}",
    );
    shop.write(
        "src/Notifications/Api/Channels.php",
        "<?php use App\\Notifications\\Infrastructure\\OrangeSms; Orbel\\Notifications\\Channel::sms(OrangeSms::class);",
    );

    assert_accepted(&shop);
}

#[test]
fn keeps_a_domain_out_of_another() {
    for (import, code) in [
        ("use App\\Products\\Domain\\Product;", ""),
        ("", "\\App\\Products\\Domain\\Product::class;"),
    ] {
        assert_refused(
            ACTION,
            &action(import, code),
            &["App\\Products\\Domain\\Product", "Gateway", "(S4)"],
        );
    }
}

#[test]
fn accepts_a_value_that_the_domains_share() {
    let shop = shop();
    shop.write(
        "src/Shared/Domain/Money.php",
        "<?php namespace App\\Shared\\Domain; final readonly class Money extends \\Orbel\\Domain\\ValueObject {}",
    );
    shop.write(ENTITY, &entity("use App\\Shared\\Domain\\Money;", ""));

    assert_accepted(&shop);
}
