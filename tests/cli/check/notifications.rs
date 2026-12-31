use crate::check::shop::{
    ACTION, ROUTES, action, assert_accepted, assert_refused, check, routes, shop,
};
use crate::sandbox::Sandbox;

const NOTIFICATION: &str = "src/Orders/Application/OrderShippedNotification.php";
const FOLDER: &str = "Notifications/Application";
const IMPORT: &str = "use App\\Notifications\\Application\\WhatsappMessage;";

/// The message of a channel that the project adds.
fn shop_with_a_message(folder: &str, interface: &str) -> Sandbox {
    let shop = shop();
    let namespace = folder.replace('/', "\\");
    shop.write(
        &format!("src/{folder}/WhatsappMessage.php"),
        &format!(
            "<?php namespace App\\{namespace}; use Orbel\\Notifications\\Message; \
             final readonly class WhatsappMessage {interface} {{}}"
        ),
    );

    shop
}

fn notification(import: &str, message: &str) -> String {
    format!(
        "<?php namespace App\\Orders\\Application; use Orbel\\Notifications\\Notification;\n\
         {import}\n\
         final readonly class OrderShippedNotification extends Notification {{ \
         public function toWhatsapp(): {message} {{ return new {message}(); }} }}"
    )
}

#[test]
fn lets_a_notification_name_the_message_of_an_added_channel() {
    for (import, message) in [
        (IMPORT, "WhatsappMessage"),
        ("", "\\App\\Notifications\\Application\\WhatsappMessage"),
    ] {
        let shop = shop_with_a_message(FOLDER, "implements Message");
        shop.write(NOTIFICATION, &notification(import, message));

        assert_accepted(&shop);
    }
}

#[test]
fn refuses_in_a_notification_what_is_not_the_message_of_a_channel() {
    for (folder, interface) in [
        (FOLDER, ""),
        (FOLDER, "implements \\App\\Notifications\\Message"),
        ("Notifications/Infrastructure", "implements Message"),
        ("Users/Application", "implements Message"),
    ] {
        let shop = shop_with_a_message(folder, interface);
        let import = format!("use App\\{}\\WhatsappMessage;", folder.replace('/', "\\"));
        shop.write(NOTIFICATION, &notification(&import, "WhatsappMessage"));

        assert!(check(&shop).contains("(S4)"), "{folder} {interface}");
    }
}

#[test]
fn refuses_beside_a_message_the_import_of_another_class() {
    let shop = shop_with_a_message(FOLDER, "implements Message");
    let imports = format!("{IMPORT}\nuse App\\Users\\Application\\ListUsers;");
    shop.write(NOTIFICATION, &notification(&imports, "WhatsappMessage"));

    let refusals = check(&shop);
    assert_eq!(refusals.matches("(S4)").count(), 1, "{refusals}");
    assert!(refusals.contains("ListUsers"), "{refusals}");
}

#[test]
fn refuses_the_message_of_an_added_channel_outside_a_notification() {
    for (file, content) in [
        (ACTION, action(IMPORT, "")),
        (ROUTES, routes(IMPORT)),
        (
            "src/Orders/Infrastructure/OrderShippedNotification.php",
            notification(IMPORT, "WhatsappMessage")
                .replace("s\\Application;", "s\\Infrastructure;"),
        ),
    ] {
        let shop = shop_with_a_message(FOLDER, "implements Message");
        shop.write(file, &content);

        assert!(check(&shop).contains("(S4)"), "{content}");
    }
}

#[test]
fn says_where_the_message_of_an_added_channel_stays() {
    for folder in [
        "Orders/Application",
        "Orders/Domain",
        "Orders/Infrastructure",
        "Notifications/Infrastructure",
    ] {
        let shop = shop_with_a_message(folder, "implements Message");

        assert_eq!(
            check(&shop),
            format!(
                "src/{folder}/WhatsappMessage.php:1: the message of a channel that the project \
                 adds stays in src/Notifications/Application/. Move the file there. (S4)\n"
            )
        );
    }
}

#[test]
fn refuses_the_interface_of_the_messages_in_the_application_of_another_domain() {
    for class in [
        "enum ShipOrder implements Message {}",
        "final class ShipOrder { public function run(Message $message): void {} }",
        "final class ShipOrder { public function run() { new class implements Message {}; } }",
    ] {
        assert_refused(
            "src/Orders/Application/ShipOrder.php",
            &format!(
                "<?php namespace App\\Orders\\Application; \
                 use Orbel\\Notifications\\Message; {class}"
            ),
            &["cannot use Orbel\\Notifications\\Message", "(S3)"],
        );
    }
}

#[test]
fn lets_a_class_beside_the_messages_receive_any_of_them() {
    let shop = shop();
    shop.write(
        "src/Notifications/Application/MessageLength.php",
        "<?php namespace App\\Notifications\\Application; use Orbel\\Notifications\\Message; \
         final class MessageLength { public function of(Message $message): int { return 0; } }",
    );

    assert_accepted(&shop);
}
