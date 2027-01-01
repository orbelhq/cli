use std::fs;
use std::os::unix::fs::PermissionsExt;

use super::{INIT, docker, project, value};

fn password_in(address: &str) -> &str {
    address.split([':', '@']).nth(2).unwrap()
}

/// The files that Docker gives to this program.
fn settings_of<'text>(compose: &'text str, service: &str) -> &'text str {
    let (_, lines) = compose.split_once(&format!("\n  {service}:\n")).unwrap();
    let mut files = lines.lines().filter(|line| line.contains("env_file:"));

    files.next().unwrap().trim()
}

#[test]
fn each_program_has_its_own_account() {
    let project = project("DATABASE_URL=sqlite:data/app.db\n");

    docker(&project, &INIT);

    let [api, migrate, backup, database] = ["api", "migrate", "backup", "postgresql"]
        .map(|name| project.read(&format!("deploy/{name}.env")));
    let [of_the_api, of_migrate] = [api, migrate].map(|file| value(&file, "DATABASE_URL"));
    assert!(of_the_api.starts_with("postgresql://api:"), "{of_the_api}");
    assert!(of_migrate.starts_with("postgresql://app:"), "{of_migrate}");
    assert_eq!(value(&backup, "DATABASE_URL"), of_migrate);
    assert_eq!(value(&database, "API_PASSWORD"), password_in(&of_the_api));
    assert_eq!(value(&database, "APP_PASSWORD"), password_in(&of_migrate));
    assert_ne!(password_in(&of_the_api), password_in(&of_migrate));
}

#[test]
fn the_api_never_has_the_account_that_changes_the_tables() {
    let project = project("");

    docker(&project, &INIT);

    let compose = project.read("deploy/compose.yaml");
    let api = "env_file: [{path: api.env, format: raw}]";
    assert_eq!(settings_of(&compose, "api"), api);
    assert_eq!(settings_of(&compose, "worker"), api);
    for name in ["migrate", "backup"] {
        let files = settings_of(&compose, name);
        let last = format!("{{path: {name}.env, format: raw}}]");
        assert!(files.ends_with(&last), "{files}");
    }
}

#[test]
fn the_settings_of_the_project_follow_without_those_of_a_machine() {
    let project = project(
        "# Mine.\nDATABASE_URL=sqlite:data/app.db\nENVIRONMENT=local\nOPENAPI=public\n\
         PORT=3000\nMETRICS_PORT=3001\nEMAIL_URL=\nAUTH_KEY=old\n",
    );

    docker(&project, &INIT);

    let settings = project.read("deploy/api.env");
    assert!(settings.contains("EMAIL_URL=\n"), "{settings}");
    for name in ["ENVIRONMENT", "OPENAPI", "PORT=", "#"] {
        assert!(!settings.contains(name), "{name}: {settings}");
    }
    assert_eq!(value(&settings, "AUTH_KEY").len(), 44);
}

#[test]
fn the_address_for_an_ai_is_never_the_one_of_a_machine() {
    for (example, address) in [
        ("http://localhost:8000", "https://api.example.com"),
        ("https://api.shop.com", "https://api.shop.com"),
    ] {
        let project = project(&format!("PUBLIC_URL={example}\n"));

        docker(&project, &INIT);

        let settings = project.read("deploy/api.env");
        assert_eq!(value(&settings, "PUBLIC_URL"), address);
    }
}

#[test]
fn the_private_machines_of_the_project_stay_allowed() {
    for (example, hosts) in [
        ("", "postgresql:5432"),
        ("ALLOWED_PRIVATE_HOSTS=\n", "postgresql:5432"),
        (
            "ALLOWED_PRIVATE_HOSTS=10.0.0.5:8080\n",
            "10.0.0.5:8080,postgresql:5432",
        ),
    ] {
        let project = project(example);

        docker(&project, &INIT);

        let settings = project.read("deploy/api.env");
        assert_eq!(value(&settings, "ALLOWED_PRIVATE_HOSTS"), hosts);
    }
}

#[test]
fn the_copies_never_go_where_the_files_of_the_api_are() {
    let project = project("FILE_STORE=s3\nS3_BUCKET=files\nS3_ACCESS_KEY_ID=key\n");

    docker(&project, &INIT);

    let backup = project.read("deploy/backup.env");
    for line in ["FILE_STORE=local", "S3_BUCKET=", "S3_ACCESS_KEY_ID="] {
        assert!(backup.lines().any(|found| found == line), "{line}");
    }
}

#[test]
fn only_the_person_reads_the_passwords_and_git_never_has_them() {
    let project = project("");

    docker(&project, &INIT);

    for name in ["api", "migrate", "backup", "postgresql"] {
        let file = fs::metadata(project.path(&format!("deploy/{name}.env"))).unwrap();
        assert_eq!(file.permissions().mode() & 0o777, 0o600, "{name}");
    }
    assert_eq!(project.read("deploy/.gitignore"), "*.env\n");
}
