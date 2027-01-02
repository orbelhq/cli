use crate::check::shop::{assert_accepted, shop};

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
