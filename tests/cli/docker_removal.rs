use crate::docker::{docker, project, project_that_uses_redis};

#[test]
fn a_port_that_cannot_be_read_may_be_the_one_in_use() {
    let project = project_that_uses_redis();
    let edited = project.read("compose.yaml").replace("127.0.0.1", "[::1]");
    project.write("compose.yaml", &edited);

    assert_eq!(docker(&project, &["remove", "redis", "--yes"]).0, 1);
    assert_eq!(project.read("compose.yaml"), edited);
}

#[test]
fn a_service_that_the_project_uses_is_not_removed() {
    let project = project_that_uses_redis();

    let (code, answer) = docker(&project, &["remove", "redis", "--yes"]);

    assert_eq!(code, 1);
    assert!(answer.contains("Change REDIS_URL first, in .env"));
    assert!(project.read("compose.yaml").contains("redis:8"));
}

#[test]
fn without_a_terminal_a_removal_shows_the_lines_and_changes_nothing() {
    let project = project("");
    docker(&project, &["add", "redis"]);
    let before = project.read("compose.yaml");

    let (code, answer) = docker(&project, &["remove", "redis"]);

    assert_eq!(code, 1);
    assert!(answer.contains("    image: redis:8-alpine\n"));
    assert!(answer.contains("orbel docker remove redis --yes"));
    assert_eq!(project.read("compose.yaml"), before);
}

#[test]
fn a_removal_stops_the_service_and_keeps_its_data() {
    let project = project("");
    docker(&project, &["add", "redis"]);

    let (code, answer) = docker(&project, &["remove", "redis", "--yes"]);

    assert_eq!(code, 0);
    assert!(answer.contains("run: docker volume rm shop_redis"));
    // The file has already changed when the service stops, so a start that runs sees it.
    assert_eq!(project.read("docker_calls"), "0\n");
    assert!(!project.read("compose.yaml").contains("redis"));
}

#[test]
fn memcached_has_no_data_to_keep() {
    let project = project("MEMCACHED_URL=memcached://127.0.0.1:11211\n");

    let (_, added) = docker(&project, &["init"]);
    let file = project.read("compose.yaml");
    let (code, removed) = docker(&project, &["remove", "memcached", "--yes"]);

    assert!(added.contains("MEMCACHED_URL=memcached://127.0.0.1:2"));
    assert!(file.contains("memcached:1") && !file.contains("volumes:"));
    assert_eq!(code, 0);
    assert!(removed.ends_with("memcached is removed.\n"));
}
