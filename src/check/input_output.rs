/// The functions and classes of PHP that reach a file, the network, a request or another program.
const NAMES: [&str; 70] = [
    "checkdnsrr",
    "chmod",
    "copy",
    "dir",
    "directoryiterator",
    "error_log",
    "exec",
    "filesystemiterator",
    "filter_input",
    "filter_input_array",
    "fopen",
    "fsockopen",
    "get_headers",
    "getenv",
    "gethostbyaddr",
    "gethostbyname",
    "gethostbynamel",
    "getimagesize",
    "getmxrr",
    "glob",
    "globiterator",
    "gzfile",
    "gzopen",
    "hash_file",
    "hash_hmac_file",
    "header",
    "http_response_code",
    "include",
    "is_dir",
    "is_executable",
    "is_file",
    "is_link",
    "is_readable",
    "is_writable",
    "is_writeable",
    "link",
    "lstat",
    "mail",
    "mb_send_mail",
    "md5_file",
    "mkdir",
    "move_uploaded_file",
    "opendir",
    "openlog",
    "parse_ini_file",
    "passthru",
    "popen",
    "putenv",
    "readfile",
    "readgzfile",
    "recursivedirectoryiterator",
    "rename",
    "request_parse_body",
    "rmdir",
    "scandir",
    "setcookie",
    "setrawcookie",
    "sha1_file",
    "shell_exec",
    "simplexml_load_file",
    "soapclient",
    "stat",
    "symlink",
    "syslog",
    "system",
    "tempnam",
    "tmpfile",
    "touch",
    "unlink",
    "ziparchive",
];

/// Those of one extension share the beginning of their names.
const EXTENSIONS: [&str; 15] = [
    "curl_",
    "dba_",
    "dns_",
    "file",
    "ftp_",
    "ldap_",
    "memcache",
    "pfsockopen",
    "proc_",
    "redis",
    "session",
    "socket",
    "splfile",
    "stream_context",
    "stream_socket",
];

const DATABASE_EXTENSIONS: [&str; 8] = [
    "mongodb\\",
    "mysqli",
    "oci_",
    "odbc_",
    "pdo",
    "pg_",
    "pgsql\\",
    "sqlite3",
];

const SUPERGLOBALS: [&str; 9] = [
    "GLOBALS", "_COOKIE", "_ENV", "_FILES", "_GET", "_POST", "_REQUEST", "_SERVER", "_SESSION",
];

pub(crate) fn is_input_output(name: &str) -> bool {
    let name = name.to_ascii_lowercase();

    NAMES.contains(&name.as_str())
        || EXTENSIONS
            .iter()
            .any(|extension| name.starts_with(extension))
        || is_database(&name)
}

pub(crate) fn is_database(name: &str) -> bool {
    let name = name.to_ascii_lowercase();

    DATABASE_EXTENSIONS
        .iter()
        .any(|extension| name.starts_with(extension))
}

pub(crate) fn is_superglobal(variable: &str) -> bool {
    SUPERGLOBALS.contains(&variable)
}

/// These two addresses open the memory of the program, not a file.
pub(crate) fn is_memory_stream(address: &str) -> bool {
    address.starts_with("php://memory") || address.starts_with("php://temp")
}
