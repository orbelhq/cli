use crate::check::place::Layer;

const DOMAIN_WORDS: [&str; 10] = [
    "Orbel\\Domain\\AggregateRoot",
    "Orbel\\Domain\\Error\\Conflict",
    "Orbel\\Domain\\Error\\Invalid",
    "Orbel\\Domain\\Error\\Missing",
    "Orbel\\Domain\\FileId",
    "Orbel\\Domain\\Identifier",
    "Orbel\\Domain\\ListOf",
    "Orbel\\Domain\\ValueObject",
    "Orbel\\Number\\Number",
    "Orbel\\Number\\Shares",
];

const APPLICATION_WORDS: [&str; 22] = [
    "Orbel\\Action\\Caller",
    "Orbel\\Action\\Page",
    "Orbel\\Action\\UnitOfWork",
    "Orbel\\Action\\View",
    "Orbel\\Files\\Files",
    "Orbel\\Files\\UploadedFile",
    "Orbel\\Notifications\\EmailMessage",
    "Orbel\\Notifications\\Notification",
    "Orbel\\Notifications\\PushMessage",
    "Orbel\\Notifications\\SmsMessage",
    "Orbel\\Observability\\Log",
    "Orbel\\Security\\Accounts",
    "Orbel\\Security\\NewSession",
    "Orbel\\Security\\NextStep",
    "Orbel\\Security\\SignIns",
    "Orbel\\Security\\Way",
    "Orbel\\Validation\\Between",
    "Orbel\\Validation\\Example",
    "Orbel\\Validation\\File",
    "Orbel\\Validation\\Length",
    "Orbel\\Validation\\OneOf",
    "Orbel\\Validation\\Paging",
];

/// PHP reaches a database, the network, a file or another program with a name that begins so.
const WAYS_OUT: [&str; 30] = [
    "curl",
    "dba_",
    "exec",
    "fopen",
    "file_get_contents",
    "file_put_contents",
    "fsockopen",
    "ftp_",
    "ldap_",
    "mail",
    "memcache",
    "mongodb\\",
    "mysqli",
    "oci_",
    "odbc_",
    "passthru",
    "pdo",
    "pfsockopen",
    "pg_",
    "pgsql\\",
    "popen",
    "proc_open",
    "readfile",
    "redis",
    "shell_exec",
    "soapclient",
    "socket",
    "sqlite3",
    "stream_socket",
    "system",
];

const PHP_NAMESPACES: [&str; 3] = ["BcMath\\", "Dom\\", "Uri\\"];

pub(crate) enum Owner<'name> {
    Project {
        domain: &'name str,
        layer: Option<Layer>,
    },
    Kernel,
    Php,
    Chance,
    /// A library, or a part of PHP that leaves the program.
    Outside,
}

impl<'name> Owner<'name> {
    pub(crate) fn of(name: &'name str) -> Self {
        if let Some(inside) = name.strip_prefix("App\\") {
            let mut parts = inside.split('\\');
            let domain = parts.next().unwrap_or(inside);

            return Self::Project {
                domain,
                layer: parts.next().and_then(Layer::from_folder),
            };
        }

        match name {
            _ if name.starts_with("Orbel\\") => Self::Kernel,
            _ if name.starts_with("Random\\") => Self::Chance,
            _ if leaves_the_program(name) || is_library(name) => Self::Outside,
            _ => Self::Php,
        }
    }
}

pub(crate) fn gives(name: &str, layer: Layer) -> bool {
    match layer {
        Layer::Domain => DOMAIN_WORDS.contains(&name),
        Layer::Application => DOMAIN_WORDS.contains(&name) || APPLICATION_WORDS.contains(&name),
        Layer::Infrastructure => true,
        Layer::Api => !name.starts_with("Orbel\\Persistence"),
    }
}

fn is_library(name: &str) -> bool {
    name.contains('\\') && !PHP_NAMESPACES.iter().any(|php| name.starts_with(php))
}

fn leaves_the_program(name: &str) -> bool {
    let name = name.to_ascii_lowercase();

    WAYS_OUT.iter().any(|way| name.starts_with(way))
}
