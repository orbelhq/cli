use crate::sandbox::{Sandbox, text};

/// Writes down what it receives.
pub(crate) const FAKE_DOCKER: &str = "#!/bin/sh\n\
    case \"$*\" in\n\
    *' --quiet') exec cat > /dev/null ;;\n\
    *' json') echo '{\"volumes\": {\"redis\": {\"name\": \"shop_redis\"}}}'; exit ;;\n\
    *' up '*) cp health_after_up health ;;\n\
    *' stop '*) grep -q redis: || exit 1; sleep 0.5; echo stopped >> docker_calls; exit ;;\n\
    *' rm '*) grep -c redis: compose.yaml >> docker_calls; exec cat > /dev/null ;;\n\
    *) exec cat health ;;\n\
    esac\n\
    echo \"$*\" >> docker_calls\n\
    trap 'exit 0' TERM\n\
    while true; do sleep 0.1; done";

pub(crate) fn project(env_file: &str) -> Sandbox {
    let project = Sandbox::with_program(
        "4.0.0",
        "echo \"$1\" >> launches; [ \"$1\" = migrate ] || exec sleep 60",
    );
    project.write_program("vendor/bin/docker", FAKE_DOCKER);
    project.write("health", "");
    project.write(".env", env_file);

    project
}

/// The exit code, then what the command says.
pub(crate) fn docker(project: &Sandbox, arguments: &[&str]) -> (i32, String) {
    let arguments = [&["docker"], arguments].concat();
    let output = project.orbel(&arguments).output().unwrap();

    (
        output.status.code().unwrap(),
        text(&output.stdout) + &text(&output.stderr),
    )
}

pub(crate) fn project_that_uses_redis() -> Sandbox {
    let project = project("");
    let (_, answer) = docker(&project, &["add", "redis"]);
    project.write(".env", &setting(&answer, "REDIS_URL="));

    project
}

/// The line that a command gives for `.env`.
fn setting(answer: &str, name: &str) -> String {
    let line = answer.lines().find(|line| line.starts_with(name));

    format!("{}\n", line.unwrap())
}

#[test]
fn prepares_the_services_that_the_project_uses_and_those_that_are_named() {
    let project = project("DATABASE_URL=postgresql://app@db/shop\n");

    let (code, answer) = docker(&project, &["init", "--with", "redis"]);

    assert_eq!(code, 0);
    let address = setting(&answer, "DATABASE_URL=");
    let port = address.split([':', '/']).nth(5).unwrap();
    let file = project.read("compose.yaml");
    assert!(file.contains(&format!("\"127.0.0.1:{port}:5432\"")));
    assert!(file.contains("redis:8"));
    assert_eq!(
        project.read(".env"),
        "DATABASE_URL=postgresql://app@db/shop\n"
    );
}

#[test]
fn before_the_first_start_the_example_says_what_the_project_uses() {
    let project = Sandbox::with_program("4.0.0", "");
    project.write_program("vendor/bin/docker", FAKE_DOCKER);
    project.write(".env.example", "DATABASE_URL=mysql://app@db/shop\n");

    assert_eq!(docker(&project, &["init"]).0, 0);
    assert!(project.read("compose.yaml").contains("mysql:8.4"));
}

#[test]
fn a_project_without_service_must_name_one() {
    let project = project("DATABASE_URL=sqlite:data/app.db\n");

    let (code, answer) = docker(&project, &["init"]);

    assert_eq!(code, 2);
    assert!(answer.contains("orbel docker init --with postgresql"));
    assert!(!project.path("compose.yaml").exists());
}

#[test]
fn two_projects_never_share_their_data() {
    let names = [project(""), project("")].map(|project| {
        docker(&project, &["add", "redis"]);
        project
            .read("compose.yaml")
            .lines()
            .nth(1)
            .map(str::to_owned)
    });

    assert_ne!(names[0], names[1]);
}

#[test]
fn refuses_a_second_database() {
    let project = project("");
    docker(&project, &["add", "postgresql"]);
    let before = project.read("compose.yaml");

    let (code, answer) = docker(&project, &["add", "mysql"]);

    assert_eq!(code, 1);
    assert!(answer.contains("postgresql and mysql cannot be together"));
    assert_eq!(project.read("compose.yaml"), before);
}

#[test]
fn never_changes_a_file_that_is_already_there() {
    let project = project("");
    project.write("compose.yaml", "services:\n\nvolumes:\n");

    for arguments in [&["init", "--with", "redis"][..], &["add", "redis"]] {
        assert_eq!(docker(&project, arguments).0, 1);
    }

    assert_eq!(project.read("compose.yaml"), "services:\n\nvolumes:\n");
}

#[test]
fn keeps_a_line_added_by_hand() {
    let project = project("");
    docker(&project, &["add", "redis"]);
    let edited = project.read("compose.yaml") + "  mine: {}\n";
    project.write("compose.yaml", &edited);

    docker(&project, &["add", "postgresql"]);
    docker(&project, &["remove", "postgresql", "--yes"]);

    assert_eq!(project.read("compose.yaml"), edited);
}

#[test]
fn a_change_that_docker_cannot_read_is_not_written() {
    let project = project("");
    docker(&project, &["add", "redis"]);
    let before = project.read("compose.yaml");
    project.write_program(
        "vendor/bin/docker",
        "#!/bin/sh\necho 'the file is wrong' >&2; exit 1",
    );

    let (code, answer) = docker(&project, &["add", "postgresql"]);

    assert_eq!(code, 1);
    assert!(answer.contains("the file is wrong"));
    assert_eq!(project.read("compose.yaml"), before);
}

#[test]
fn a_file_with_another_name_of_docker_is_not_hidden() {
    let project = project("");
    project.write("docker-compose.yml", "services:\n");

    let (code, answer) = docker(&project, &["add", "redis"]);

    assert_eq!(code, 1);
    assert!(answer.contains("docker-compose.yml was written by hand"));
    assert!(!project.path("compose.yaml").exists());
}

#[test]
fn a_port_that_cannot_be_read_may_be_the_one_in_use() {
    let project = project_that_uses_redis();
    let edited = project.read("compose.yaml").replace("127.0.0.1", "[::1]");
    project.write("compose.yaml", &edited);

    assert_eq!(docker(&project, &["remove", "redis", "--yes"]).0, 1);
    assert_eq!(project.read("compose.yaml"), edited);
}

#[test]
fn says_which_words_are_services() {
    let project = project("");

    let (code, answer) = docker(&project, &["add", "mongodb"]);

    assert_eq!(code, 2);
    assert!(answer.contains("postgresql, mysql, redis"));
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
fn without_a_terminal_a_shell_gives_the_command_to_write() {
    let project = project("");
    let (_, absent) = docker(&project, &["shell", "redis"]);
    docker(&project, &["add", "redis"]);

    let (code, answer) = docker(&project, &["shell", "redis"]);

    assert!(absent.contains("run: orbel docker add redis"));

    assert_eq!(code, 1);
    assert!(answer.contains("docker compose exec -T redis redis-cli"));
}
