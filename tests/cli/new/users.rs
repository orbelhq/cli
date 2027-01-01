use super::{folder, new};
use crate::add_auth::{CORE_TABLES, FILES_OF_THE_PACKAGE};

#[test]
fn auth_writes_the_users_of_the_project() {
    let folder = folder();
    for table in CORE_TABLES {
        let stub = format!("src/Persistence/Migration/stubs/create_{table}.sql");
        folder.write(
            &format!("registry/vendor/orbel/framework/{stub}"),
            &format!("CREATE TABLE {table} (id TEXT);\n"),
        );
    }
    for (file, text) in FILES_OF_THE_PACKAGE {
        folder.write(&format!("registry/auth/stubs/{file}"), text);
    }
    folder.write(
        "registry/vendor/composer/installed.json",
        r#"{"packages": [{"name": "orbel/auth", "version": "v4.0.1"}]}"#,
    );

    let (code, answer) = new(&folder, "shop --language php --with auth");

    assert_eq!(code, 0, "{answer}");
    assert!(folder.path("shop/src/Users/Domain/User.php").exists());
    assert!(folder.read("shop/copied-code.json").contains("orbel/auth"));
    assert!(answer.contains("cd shop"), "{answer}");
    assert!(answer.ends_with("orbel run CreateUser email=you@example.com role=admin\n"));
    assert!(
        folder
            .read("composer.log")
            .ends_with("\ncomposer require --no-interaction orbel/auth:^4.0@beta\n")
    );
}
