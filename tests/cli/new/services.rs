use super::{folder, new};

#[test]
fn writes_the_usual_address_of_each_service_without_docker() {
    let folder = folder();

    let (code, answer) = new(
        &folder,
        "My-Shop --language php --database postgresql --with redis,memcached",
    );

    assert_eq!(code, 0, "{answer}");
    let example = folder.read("My-Shop/.env.example");
    for line in [
        "DATABASE_URL=postgresql://user@localhost/my_shop\n",
        "REDIS_URL=redis://localhost:6379\n",
        "RATE_LIMIT_STORE=redis\n",
        "MEMCACHED_URL=memcached://localhost:11211\n",
        "CACHE_STORE=memcached\n",
    ] {
        assert!(example.contains(line), "{example}");
        assert!(answer.contains(line), "{answer}");
    }
    assert!(!example.contains("sqlite"));
    assert!(answer.contains("Create the database my_shop"));
    assert!(!folder.path("My-Shop/compose.yaml").exists());
}

#[test]
fn a_service_without_database_needs_no_password() {
    let folder = folder();

    let (_, answer) = new(&folder, "shop --language php --with redis");

    assert!(!answer.contains("password"), "{answer}");
}

#[test]
fn docker_runs_the_services_at_the_addresses_of_the_settings() {
    let folder = folder();

    let (code, answer) = new(
        &folder,
        "shop --language php --database mysql --with redis --docker",
    );

    assert_eq!(code, 0, "{answer}");
    let compose = folder.read("shop/compose.yaml");
    let example = folder.read("shop/.env.example");
    assert!(compose.contains("name: shop-"));
    for address in [
        "DATABASE_URL=mysql://app:local@127.0.0.1:",
        "REDIS_URL=redis://127.0.0.1:",
    ] {
        let port = &example.split_once(address).unwrap().1[..5];
        assert_eq!(compose.matches(&format!("127.0.0.1:{port}:")).count(), 1);
    }
    assert!(answer.contains("compose.yaml is ready"));
    assert!(!answer.contains("Create the database"));
}

#[test]
fn a_service_named_twice_comes_once() {
    let folder = folder();

    new(&folder, "shop --language php --with redis,redis --docker");

    let compose = folder.read("shop/compose.yaml");
    assert_eq!(compose.matches("image: redis").count(), 1, "{compose}");
}

#[test]
fn docker_is_not_needed_before_the_first_start() {
    let folder = folder();
    folder.write_program("vendor/bin/docker", "#!/bin/sh\nexit 1");

    assert_eq!(
        new(&folder, "shop --language php --with redis --docker").0,
        0
    );
}
