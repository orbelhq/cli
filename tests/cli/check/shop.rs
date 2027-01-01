use crate::sandbox::{Sandbox, text};

pub(crate) const ACTION: &str = "src/Orders/Application/CancelOrder.php";
pub(crate) const ENTITY: &str = "src/Orders/Domain/Order.php";
pub(crate) const QUERIES: &str = "src/Orders/Infrastructure/SqlOrderQueries.php";
pub(crate) const REPOSITORY: &str = "src/Orders/Infrastructure/SqlOrderRepository.php";
pub(crate) const ROUTES: &str = "src/Orders/EntryPoints/OrderRoutes.php";

pub(crate) fn shop() -> Sandbox {
    let shop = Sandbox::with_program("4.0.0", "exit 9");

    shop.write(ENTITY, &entity("", ""));
    shop.write(ACTION, &action("", "$order->cancel($caller->now);"));
    shop.write(QUERIES, &queries("return Order::oldBefore($caller->now);"));
    shop.write(ROUTES, &routes(""));
    shop.write(
        "src/Orders/Domain/OrderId.php",
        "<?php namespace App\\Orders\\Domain; final readonly class OrderId extends \
         \\Orbel\\Domain\\Identifier {}",
    );
    shop.write(
        "src/Orders/Domain/Errors/OrderAlreadyShipped.php",
        "<?php namespace App\\Orders\\Domain\\Errors; final class OrderAlreadyShipped extends \
         \\Orbel\\Domain\\Error\\Conflict {}",
    );
    shop.write(
        "src/Orders/Application/ShipOrder.php",
        "<?php namespace App\\Orders\\Application; final class ShipOrder { public function run(): \
         void {} }",
    );
    shop.write(
        REPOSITORY,
        "<?php namespace App\\Orders\\Infrastructure; use Orbel\\Persistence\\Database; final \
         class SqlOrderRepository {}",
    );

    shop
}

pub(crate) fn entity(import: &str, code: &str) -> String {
    format!(
        "<?php\n\nnamespace App\\Orders\\Domain;\n\nuse Orbel\\Domain\\AggregateRoot;\n{import}\n\
        final class Order extends AggregateRoot\n{{\n\
            public function cancel(\\DateTimeImmutable $now): void\n    {{\n        {code}\n\
                }}\n}}\n"
    )
}

pub(crate) fn action(import: &str, code: &str) -> String {
    format!(
        "<?php\n\nnamespace App\\Orders\\Application;\n\nuse App\\Orders\\Domain\\Order;\n\
         {import}\n\
        final readonly class CancelOrder\n{{\n    public function run(\\Orbel\\Application\\Caller \
        $caller, Order $order): void\n    {{\n        {code}\n    }}\n}}\n"
    )
}

pub(crate) fn queries(code: &str) -> String {
    format!(
        "<?php\n\nnamespace App\\Orders\\Infrastructure;\n\nuse App\\Orders\\Domain\\Order;\n\
         use Orbel\\Persistence\\Reads;\n\
        final class SqlOrderQueries\n{{\n    public function find(\\Orbel\\Application\\Caller \
        $caller, Reads $reads)\n    {{\n        {code}\n    }}\n}}\n"
    )
}

pub(crate) fn repository(code: &str) -> String {
    format!(
        "<?php namespace App\\Orders\\Infrastructure;\n\
        final class SqlOrderRepository {{ public function save() {{ {code} }} }}"
    )
}

pub(crate) fn routes(import: &str) -> String {
    format!(
        "<?php\n\nuse App\\Orders\\Application\\CancelOrder;\nuse Orbel\\Routing\\Route;\n\
         {import}\n\
        Route::post('/v1/orders/{{orderId}}/cancel', CancelOrder::class);\n"
    )
}

pub(crate) fn check(project: &Sandbox) -> String {
    let output = project.orbel(&["check"]).output().unwrap();
    assert_eq!(text(&output.stdout), "");
    assert_eq!(output.status.code(), Some(1));

    text(&output.stderr)
}

/// The refusals of the shop once one of its files has changed.
pub(crate) fn refusals(file: &str, content: &str) -> String {
    let shop = shop();
    shop.write(file, content);

    check(&shop)
}

pub(crate) fn assert_refused(file: &str, content: &str, expected: &[&str]) {
    let refusals = refusals(file, content);

    assert_eq!(
        refusals.lines().count(),
        1,
        "one refusal for:\n{content}\n{refusals}"
    );
    assert!(refusals.starts_with(file), "{refusals}");
    for part in expected {
        assert!(refusals.contains(part), "no {part:?} in {refusals}");
    }
}

pub(crate) fn assert_accepted(project: &Sandbox) {
    let output = project.orbel(&["check"]).output().unwrap();

    assert_eq!(text(&output.stderr), "");
    assert_eq!(
        text(&output.stdout),
        "layers: OK\nknown vulnerabilities: none\n"
    );
}

pub(crate) fn assert_accepts(file: &str, content: &str) {
    let shop = shop();
    shop.write(file, content);

    assert_accepted(&shop);
}
