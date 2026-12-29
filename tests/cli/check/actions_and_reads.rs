use crate::check::shop::{
    ACTION, ENTITY, QUERIES, REPOSITORY, action, assert_accepted, assert_refused, entity, queries,
    repository, shop,
};

#[test]
fn lets_only_the_action_create_an_identifier() {
    let shop = shop();
    shop.write(
        ACTION,
        &action("use App\\Orders\\Domain\\OrderId;", "OrderId::new();"),
    );
    assert_accepted(&shop);

    assert_refused(
        ENTITY,
        &entity("", "OrderId::new();"),
        &["OrderId::new()", "(C7)"],
    );
    assert_refused(
        ENTITY,
        &entity("", "$create = OrderId::new(...);"),
        &["OrderId::new()", "(C7)"],
    );
}

#[test]
fn refuses_an_action_that_calls_another() {
    assert_refused(
        ACTION,
        &action("", "new ShipOrder()->run();"),
        &["App\\Orders\\Application\\ShipOrder", "(C10)"],
    );
}

#[test]
fn refuses_a_read_that_uses_what_can_write() {
    for (code, name) in [
        ("$reads->all(Order::class);", "App\\Orders\\Domain\\Order"),
        (
            "fn (\\App\\Orders\\Application\\OrderRepository $orders) => 1;",
            "OrderRepository",
        ),
        ("new SqlOrderRepository();", "SqlOrderRepository"),
        (
            "\\Orbel\\Persistence\\Database::class;",
            "Orbel\\Persistence\\Database",
        ),
        (
            "\\Orbel\\Application\\UnitOfWork::class;",
            "Orbel\\Application\\UnitOfWork",
        ),
        (
            "\\Orbel\\Persistence\\SqlUnitOfWork::class;",
            "SqlUnitOfWork",
        ),
        ("new \\PDO('sqlite:a');", "PDO"),
        ("new \\Pdo\\Sqlite('a');", "Pdo\\Sqlite"),
        ("new \\mysqli('a');", "mysqli"),
    ] {
        assert_refused(
            QUERIES,
            &queries(code),
            &[name, "Orbel\\Persistence\\Reads", "(D2)"],
        );
    }
}

#[test]
fn lets_the_infrastructure_run_what_is_not_an_action() {
    let shop = shop();
    shop.write(
        "src/Orders/Infrastructure/Export.php",
        "<?php namespace App\\Orders\\Infrastructure; final class Export { \
         public function run(): void {} }",
    );
    shop.write(
        REPOSITORY,
        &repository("new \\App\\Orders\\Infrastructure\\Export()->run();"),
    );

    assert_accepted(&shop);
}

#[test]
fn refuses_an_infrastructure_that_calls_an_action() {
    assert_refused(
        REPOSITORY,
        &repository("new \\App\\Orders\\Application\\ShipOrder()->run();"),
        &["App\\Orders\\Application\\ShipOrder", "(C10)"],
    );
    assert_refused(
        QUERIES,
        &queries("new \\App\\Orders\\Application\\ShipOrder()->run();"),
        &["App\\Orders\\Application\\ShipOrder", "(C10)"],
    );
}

#[test]
fn lets_a_read_use_a_constant_of_the_entity() {
    let shop = shop();
    shop.write(QUERIES, &queries("return Order::PAGE_SIZE;"));

    assert_accepted(&shop);
}
