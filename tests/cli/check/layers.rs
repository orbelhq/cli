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
        (
            "use Orbel\\Http\\Client\\Http;",
            "Orbel\\Http\\Client\\Http",
        ),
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
fn keeps_http_sql_and_settings_out_of_the_application() {
    for (import, code, name) in [
        (
            "use Orbel\\Http\\Client\\Http;",
            "Http::get('https://a.b');",
            "Orbel\\Http\\Client\\Http",
        ),
        (
            "",
            "\\Orbel\\Http\\Client\\Http::fake();",
            "Orbel\\Http\\Client\\Http",
        ),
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
fn refuses_the_classes_near_the_words_that_the_kernel_gives_to_an_action() {
    for class in [
        "Orbel\\Lock\\Lock",
        "Orbel\\Validation\\File",
        "Orbel\\SignIn\\SignInMethod",
    ] {
        let import = format!("use {class};");
        assert_refused(ACTION, &action(&import, ""), &[class, "(S3)"]);
    }
}

#[test]
fn accepts_the_words_that_the_kernel_gives_to_an_action() {
    let shop = shop();
    let import = "use Orbel\\Security\\ApiKeys\\ApiKeys;\n\
        use Orbel\\Application\\{Page, UnitOfWork, View};\n\
        use Orbel\\Application\\PageRequest;\nuse Orbel\\Files\\{File, FileContent, Files};\n\
        use Orbel\\SignIn\\Credentials;\n\
        use Orbel\\Notifications\\SmsMessage;\nuse Orbel\\Decimal\\Decimal;\n\
        use Orbel\\Observability\\Log;\nuse Orbel\\Security\\{Crypt, Password, WrongCredentials};\n\
        use Orbel\\Security\\DecryptionFailed;\n\
        use Orbel\\Http\\Webhooks\\{WebhookTarget, Webhooks};\nuse Orbel\\Validation\\Length;";
    shop.write(
        ACTION,
        &action(import, "Log::info('order.cancelled', 'Order cancelled');"),
    );

    assert_accepted(&shop);
}

#[test]
fn lets_an_action_open_a_session_after_its_own_proof() {
    let shop = shop();
    let import = "use Orbel\\Security\\{NewSession, NextStep, Sessions, SessionStart};";
    shop.write(ACTION, &action(import, ""));

    assert_accepted(&shop);
}

#[test]
fn judges_an_imported_namespace_by_what_it_names() {
    let shop = shop();
    let import = "use Orbel\\Validation;";
    shop.write(ACTION, &action(import, "new Validation\\Length(1);"));
    assert_accepted(&shop);

    assert_refused(
        ACTION,
        &action("use Orbel\\Persistence;", ""),
        &["Orbel\\Persistence", "(S3)"],
    );
}

#[test]
fn keeps_the_http_client_in_the_infrastructure() {
    assert_refused(
        ROUTES,
        &routes("use Orbel\\Http\\Client\\Http;"),
        &["an HTTP call", "(C24)"],
    );
    assert_refused(
        QUERIES,
        &queries("\\Orbel\\Http\\Client\\Http::fake();"),
        &["Http::fake()", "(C24)"],
    );
}

#[test]
fn keeps_the_infrastructure_out_of_the_entry_points() {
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
fn keeps_the_entry_points_out_of_the_infrastructure() {
    let content = queries("return \\App\\Orders\\EntryPoints\\OrderRoutes::class;");

    assert_refused(
        QUERIES,
        &content,
        &["App\\Orders\\EntryPoints\\OrderRoutes", "(S3)"],
    );
}

#[test]
fn lets_the_channels_name_their_providers() {
    let shop = shop();
    shop.write(
        "src/Notifications/Infrastructure/OrangeSms.php",
        "<?php namespace App\\Notifications\\Infrastructure; final class OrangeSms implements \
         \\Orbel\\Notifications\\SmsProvider {}",
    );
    shop.write(
        "src/Notifications/Infrastructure/Channels.php",
        "<?php use App\\Notifications\\Infrastructure\\OrangeSms; \
         Orbel\\Notifications\\Channel::sms(OrangeSms::class);",
    );

    assert_accepted(&shop);
}

#[test]
fn lets_the_bindings_name_the_class_of_an_interface() {
    let shop = shop();
    shop.write(
        "src/Orders/Application/StockGateway.php",
        "<?php namespace App\\Orders\\Application; interface StockGateway {}",
    );
    shop.write(
        "src/Orders/Infrastructure/HttpStockGateway.php",
        "<?php namespace App\\Orders\\Infrastructure; use App\\Orders\\Application\\StockGateway; \
         final class HttpStockGateway implements StockGateway {}",
    );
    shop.write(
        "src/Orders/Infrastructure/Bindings.php",
        "<?php use App\\Orders\\Application\\StockGateway; \
         use App\\Orders\\Infrastructure\\HttpStockGateway; \
         Orbel\\Composition\\Bind::interface(StockGateway::class)->to(HttpStockGateway::class);",
    );

    assert_accepted(&shop);
}
