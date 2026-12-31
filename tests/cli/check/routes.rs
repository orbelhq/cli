mod addresses;
mod callers;
mod guards;

use crate::check::shop::{ROUTES, assert_accepted, routes, shop};

#[test]
fn lets_a_webhook_name_its_signature() {
    let shop = shop();
    shop.write(
        "src/Orders/Infrastructure/BankSignature.php",
        "<?php namespace App\\Orders\\Infrastructure; final class BankSignature implements \
         \\Orbel\\Http\\Webhooks\\WebhookSignature {}",
    );
    shop.write(
        ROUTES,
        &routes(
            "use App\\Orders\\Infrastructure\\BankSignature;\n\
        $webhook->signedBy(BankSignature::class);",
        ),
    );

    assert_accepted(&shop);
}
