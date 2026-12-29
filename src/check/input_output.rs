/// The functions and classes of PHP that begin so reach a file, the network, a database or another program.
const PREFIXES: [&str; 62] = [
    "chmod",
    "copy",
    "curl",
    "dba_",
    "directory",
    "dns_",
    "error_log",
    "exec",
    "file",
    "fopen",
    "fsockopen",
    "ftp_",
    "get_headers",
    "getenv",
    "gethostby",
    "glob",
    "header",
    "http_response_code",
    "ldap_",
    "mail",
    "mb_send_mail",
    "memcache",
    "mkdir",
    "mongodb\\",
    "mysqli",
    "oci_",
    "odbc_",
    "opendir",
    "openlog",
    "parse_ini_file",
    "passthru",
    "pdo",
    "pfsockopen",
    "pg_",
    "pgsql\\",
    "popen",
    "proc_open",
    "putenv",
    "readfile",
    "recursivedirectoryiterator",
    "redis",
    "rename",
    "rmdir",
    "scandir",
    "session",
    "setcookie",
    "setrawcookie",
    "shell_exec",
    "simplexml_load_file",
    "soapclient",
    "socket",
    "splfile",
    "sqlite3",
    "stream_context",
    "stream_socket",
    "symlink",
    "syslog",
    "system",
    "tempnam",
    "tmpfile",
    "touch",
    "unlink",
];

const SUPERGLOBALS: [&str; 9] = [
    "GLOBALS", "_COOKIE", "_ENV", "_FILES", "_GET", "_POST", "_REQUEST", "_SERVER", "_SESSION",
];

pub(crate) fn is_input_output(name: &str) -> bool {
    let name = name.to_ascii_lowercase();

    PREFIXES.iter().any(|prefix| name.starts_with(prefix))
}

pub(crate) fn is_superglobal(variable: &str) -> bool {
    SUPERGLOBALS.contains(&variable)
}

/// These two addresses open the memory of the program, not a file.
pub(crate) fn is_memory_stream(address: &str) -> bool {
    address.starts_with("php://memory") || address.starts_with("php://temp")
}
