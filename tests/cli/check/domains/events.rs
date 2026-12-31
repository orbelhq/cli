use crate::check::shop::{assert_accepted, assert_refused, check, shop};
use crate::sandbox::Sandbox;

const EVENT: &str = "src/Orders/Domain/Events/OrderPlaced.php";
const EVENT_CODE: &str = "<?php namespace App\\Orders\\Domain\\Events;\n\n\
                          final readonly class OrderPlaced {}";
const LISTENERS: &str = "src/Orders/EntryPoints/OrderListeners.php";

fn shop_that_listens(line: &str) -> Sandbox {
    let shop = shop();
    shop.write(EVENT, EVENT_CODE);
    shop.write(
        LISTENERS,
        &format!("<?php use App\\Orders\\Application\\ShipOrder; use Orbel\\Jobs\\Listen;\n{line}"),
    );

    shop
}

#[test]
fn refuses_an_event_that_nobody_listens_to() {
    assert_refused(
        EVENT,
        EVENT_CODE,
        &["OrderPlaced.php:3: nobody listens to OrderPlaced. Write \
             Listen::to('OrderPlaced', <Action>::class); in \
             src/<Domain>/EntryPoints/<Name>Listeners.php, or delete the event. (V10)\n"],
    );
}

#[test]
fn accepts_an_event_once_somebody_listens_to_it() {
    for line in [
        "Listen::to('OrderPlaced', ShipOrder::class);",
        "Listen::to(action: ShipOrder::class, event: 'OrderPlaced')->after('24 hours');",
        "\\Orbel\\Jobs\\Listen::TO(\"OrderPlaced\", ShipOrder::class);",
    ] {
        assert_accepted(&shop_that_listens(line));
    }
}

#[test]
fn refuses_an_event_when_the_listeners_name_another_one() {
    for line in [
        "Listen::to('OrderShipped', ShipOrder::class);",
        "Listen::to(action: ShipOrder::class, event: 'OrderShipped');",
        "Road::to('OrderPlaced', ShipOrder::class);",
    ] {
        let refusals = check(&shop_that_listens(line));

        assert!(refusals.contains("nobody listens to OrderPlaced"), "{line}");
    }
}

#[test]
fn accepts_a_trait_that_the_events_share() {
    let shop = shop_that_listens("Listen::to('OrderPlaced', ShipOrder::class);");
    shop.write(
        "src/Orders/Domain/Events/AboutAnOrder.php",
        "<?php namespace App\\Orders\\Domain\\Events; trait AboutAnOrder {}",
    );

    assert_accepted(&shop);
}

#[test]
fn leaves_to_the_core_a_name_that_only_the_running_code_knows() {
    for line in [
        "foreach (['OrderPlaced'] as $event) { Listen::to($event, ShipOrder::class); }",
        "array_map(Listen::to(...), ['OrderPlaced'], [ShipOrder::class]);",
    ] {
        assert_accepted(&shop_that_listens(line));
    }
}

#[test]
fn says_only_the_mistake_that_hides_the_listeners() {
    let shop =
        shop_that_listens("$text = \"not closed;\nListen::to('OrderPlaced', ShipOrder::class);");

    assert!(!check(&shop).contains("(V10)"));
}
