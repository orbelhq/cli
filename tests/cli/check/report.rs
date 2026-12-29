use crate::check::shop::{
    ACTION, ENTITY, action, assert_accepted, assert_refused, check, entity, refusals, shop,
};
use crate::sandbox::Sandbox;

#[test]
fn accepts_a_shop_that_follows_the_layers() {
    assert_accepted(&shop());
}

#[test]
fn accepts_a_project_without_any_domain() {
    let project = Sandbox::with_program("4.0.0", "exit 9");
    std::fs::remove_dir_all(project.path("src")).unwrap();
    assert_accepted(&project);

    std::fs::create_dir(project.path("src")).unwrap();
    assert_accepted(&project);
}

#[test]
fn says_where_what_how_and_which_rule() {
    assert_eq!(
        refusals(
            ENTITY,
            &entity("", "\\Orbel\\Http\\Client\\Http::get('https://a.b');")
        ),
        "src/Orders/Domain/Order.php:11: the domain cannot use Orbel\\Http\\Client\\Http. \
        It knows only PHP and the domain words of the kernel: receive the value as a parameter. \
        (S3)\n"
    );
}

#[test]
fn says_a_name_once_for_each_file() {
    let content = entity(
        "use Orbel\\Http\\Client\\Http;",
        "Http::get('https://a.b');\nHttp::get('https://c.d');",
    );

    assert_refused(
        ENTITY,
        &content,
        &["Order.php:6:", "Orbel\\Http\\Client\\Http", "(S3)"],
    );
}

#[test]
fn says_every_refusal_in_the_order_of_the_files() {
    let shop = shop();
    shop.write(ENTITY, &entity("use Orbel\\Http\\Client\\Http;", "time();"));
    shop.write(ACTION, &action("use Orbel\\Http\\Client\\Http;", ""));

    let refusals = check(&shop);
    let places: Vec<&str> = refusals
        .lines()
        .filter_map(|line| line.split(": ").next())
        .collect();

    assert_eq!(
        places,
        [
            "src/Orders/Application/CancelOrder.php:6",
            "src/Orders/Domain/Order.php:6",
            "src/Orders/Domain/Order.php:11",
        ]
    );
}
