use crate::add_mcp::install;
use crate::sandbox::{Sandbox, stop};

const SCRIPT: &str = "echo \"${PUBLIC_URL-none} $PORT\" >> launches\n\
    [ \"$1\" = migrate ] || exec sleep 60";

fn address_and_port(packages: &[&str], settings: &str) -> (String, String) {
    let project = Sandbox::with_program("4.0.0", SCRIPT);
    install(&project, packages);
    project.write(".env", settings);

    stop(project.start("launches", 3));

    let launches = project.read("launches");
    let (address, port) = launches.lines().last().unwrap().split_once(' ').unwrap();

    (address.to_owned(), port.to_owned())
}

#[test]
fn an_ai_finds_the_api_at_the_port_that_it_really_has() {
    let (address, port) = address_and_port(&["jwt", "mcp"], "PORT=22300\nPUBLIC_URL=\n");

    assert_eq!(address, format!("http://localhost:{port}"));
}

#[test]
fn the_address_that_the_person_wrote_stays() {
    let settings = "PORT=22400\nPUBLIC_URL=https://tunnel.example.com\n";

    assert_eq!(
        address_and_port(&["jwt", "mcp"], settings).0,
        "https://tunnel.example.com"
    );
}

#[test]
fn a_project_without_both_packages_has_no_address() {
    for packages in [["mcp"], ["jwt"]] {
        assert_eq!(address_and_port(&packages, "PORT=22500\n").0, "none");
    }
}
