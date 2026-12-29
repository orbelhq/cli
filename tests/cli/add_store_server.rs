use crate::add_store::{EXAMPLE, add, project};

#[test]
fn a_store_outside_the_database_needs_no_table() {
    for (store, advice) in [
        (
            "redis",
            "REDIS_URL is missing. To run Redis in Docker: orbel docker add redis",
        ),
        (
            "memcached",
            "MEMCACHED_URL is missing. To run Memcached in Docker: orbel docker add memcached",
        ),
    ] {
        let project = project();

        let (code, answer) = add(&project, &["cache", "--store", store]);

        assert_eq!(code, 0);
        assert!(answer.contains(advice));
        assert!(!project.path("migrations").exists());
        assert_eq!(
            project.read(".env.example"),
            format!("{EXAMPLE}CACHE_STORE={store}\n")
        );
    }
}

#[test]
fn an_empty_address_of_redis_is_missing() {
    for file in [".env", ".env.example"] {
        let project = project();
        project.write(file, "REDIS_URL=\n");

        let (_, answer) = add(&project, &["cache", "--store", "redis"]);

        assert!(answer.contains("REDIS_URL is missing."), "{file}");
    }
}

#[test]
fn does_not_ask_for_redis_when_the_project_has_its_address() {
    for file in [".env", ".env.example"] {
        let project = project();
        project.write(file, "REDIS_URL=redis://localhost:6379\n");

        let (code, answer) = add(&project, &["cache", "--store", "redis"]);

        assert_eq!(code, 0);
        assert!(!answer.contains("is missing"), "{file}");
    }
}
