use crate::check::shop::{assert_accepted, check, shop};
use crate::sandbox::Sandbox;

fn shop_with_a_copy() -> Sandbox {
    let shop = shop();
    shop.write("packages/auth/src/Otps/Otp.php", "<?php time();");
    shop.write(
        "copied-code.json",
        r#"{"packages/auth": {"package": "orbel/auth", "version": "4.0.0"}}"#,
    );

    shop
}

#[test]
fn accepts_a_package_that_orbel_copied() {
    let shop = shop_with_a_copy();
    shop.write("packages/auth/tests/.cache.php", "<?php");
    shop.write("packages/auth/vendor/tool/.rules.php", "<?php");

    assert_accepted(&shop);
}

#[test]
fn refuses_the_code_of_the_project_in_packages() {
    let shop = shop_with_a_copy();
    shop.write("packages/billing/Invoice.php", "<?php");

    assert_eq!(
        check(&shop),
        "packages/billing: packages/ holds only the code that orbel add copied. Move this code to \
         the layer of a domain, like src/Orders/Domain/. (S9)\n"
    );
}

#[test]
fn refuses_hidden_code_in_packages() {
    for file in [
        "packages/auth/src/.Otp.php",
        "packages/.mine/tests/Otp.php",
        "packages/.Otp.php",
    ] {
        let shop = shop_with_a_copy();
        shop.write(file, "<?php");

        assert_eq!(
            check(&shop),
            format!(
                "{file}: no check reads a name that starts with a dot, so PHP code in packages/ \
                 cannot have one. Remove the dot, or take the file out of packages/. (G10)\n"
            )
        );
    }
}
