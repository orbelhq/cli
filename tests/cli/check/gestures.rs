use crate::check::shop::{
    ACTION, ENTITY, QUERIES, action, assert_accepted, assert_refused, entity, queries, shop,
};

#[test]
fn keeps_the_clock_and_chance_out_of_the_business() {
    for code in [
        "new \\DateTimeImmutable();",
        "new \\DateTimeImmutable('now');",
        "new \\DateTime('-1 day');",
        "time();",
        "\\random_int(1, 6);",
        "new \\Random\\Randomizer();",
    ] {
        assert_refused(ENTITY, &entity("", code), &["(C7)"]);
        assert_refused(ACTION, &action("", code), &["(C7)"]);
    }
}

#[test]
fn accepts_a_date_that_is_written_or_received() {
    let shop = shop();
    let code = "new \\DateTimeImmutable('2028-01-01'); new \\DateTimeImmutable('@0'); new \\DateTimeImmutable($now);";
    shop.write(ENTITY, &entity("", code));

    assert_accepted(&shop);
}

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
fn refuses_a_read_that_goes_through_the_aggregate() {
    assert_refused(
        QUERIES,
        &queries("return $reads->all(Order::class);"),
        &["App\\Orders\\Domain\\Order", "(D2)"],
    );
}

#[test]
fn refuses_a_read_that_can_write() {
    assert_refused(
        QUERIES,
        &queries("return \\Orbel\\Persistence\\Database::class;"),
        &[
            "Orbel\\Persistence\\Database",
            "Orbel\\Persistence\\Reads",
            "(D2)",
        ],
    );
}
