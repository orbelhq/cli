use crate::check::shop::{assert_accepted, check, shop};

const INDEX: &str = "<?php

declare(strict_types=1);

use Orbel\\Orbel;

require dirname(__DIR__) . '/vendor/autoload.php';

Orbel::serve(dirname(__DIR__));
";

#[test]
fn refuses_in_public_all_but_its_index() {
    for name in ["upload.php", "logo.png", "images"] {
        let shop = shop();
        shop.write("public/index.php", INDEX);
        let file = if name == "images" {
            "images/logo.png"
        } else {
            name
        };
        shop.write(&format!("public/{file}"), "");

        assert_eq!(
            check(&shop).trim_end(),
            format!(
                "public/{name}: public/ holds only index.php. \
                 Move its code to src/, or remove it. (S9)"
            )
        );
    }
}

#[test]
fn refuses_an_index_that_changed_and_shows_its_text() {
    for index in [
        "<?php",
        "",
        &INDEX.replace(
            "Orbel::serve",
            "ini_set('memory_limit', '1G');\nOrbel::serve",
        ),
    ] {
        let shop = shop();
        shop.write("public/index.php", index);

        assert_eq!(
            check(&shop),
            format!(
                "public/index.php: this file stays as orbel new wrote it. Move what you added to \
                 src/, and put back the text below. (S9)\n{INDEX}"
            )
        );
    }
}

#[test]
fn accepts_the_index_of_a_new_project_with_the_line_ends_of_windows() {
    for index in [INDEX.to_owned(), INDEX.replace('\n', "\r\n")] {
        let shop = shop();
        shop.write("public/index.php", &index);

        assert_accepted(&shop);
    }
}
