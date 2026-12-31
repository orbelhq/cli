pub(crate) const MIGRATIONS: &str = "migrations";
const DATABASES: [&str; 3] = ["postgresql", "mysql", "sqlite"];

/// The core lets a database have migrations of its own.
pub(crate) fn database_folders() -> impl Iterator<Item = String> {
    DATABASES
        .iter()
        .map(|database| format!("{MIGRATIONS}/{database}"))
}
