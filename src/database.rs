//! The databases of `orbel new --db`: what a new project changes to use a server in place of `SQLite`, its default.
//! Each language does here what the section "The Database" of the `README.md` of its skeleton says.

use crate::language::{Commands, COMPOSER, NPM};

pub struct Database {
    /// The value of `--db`.
    pub name: &'static str,
    /// The `DATABASE_URL` of the project, unless `setup` writes it.
    pub url: Option<&'static str>,
    /// The SQL of the examples, written for `SQLite`, and its form on this server.
    pub sql: &'static [(&'static str, &'static str)],
    /// The changes of the code that name the driver.
    pub edits: &'static [Edit],
    /// The commands that install the driver, run in the folder of the project after those of its language.
    pub setup: Commands,
}

/// A text of a file of the skeleton, and the one that takes its place.
pub struct Edit {
    pub file: &'static str,
    pub from: &'static str,
    pub to: &'static str,
}

/// The database of a new project without `--db`: there is nothing to change.
pub const SQLITE: &str = "sqlite";
/// The `DATABASE_URL` of `SQLite` in the `.env.example` of every skeleton.
pub const SQLITE_URL: &str = "sqlite:storage/database.sqlite";

const POSTGRES: Database = Database {
    name: "postgres",
    url: Some("postgres://user:password@localhost:5432/app"),
    sql: &[(
        "id INTEGER PRIMARY KEY AUTOINCREMENT",
        "id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY",
    )],
    edits: &[],
    setup: &[],
};

const MYSQL: Database = Database {
    name: "mysql",
    url: Some("mysql://user:password@localhost:3306/app"),
    sql: &[
        (
            "id INTEGER PRIMARY KEY AUTOINCREMENT",
            "id BIGINT AUTO_INCREMENT PRIMARY KEY",
        ),
        // A name between quotes is between backquotes, and `lines` is a reserved word.
        ("\"", "`"),
        // A key has a length.
        ("id TEXT PRIMARY KEY", "id VARCHAR(36) PRIMARY KEY"),
        (" lines TEXT", " `lines` TEXT"),
        // TEXT ends at 64 KB.
        ("response TEXT", "response MEDIUMTEXT"),
    ],
    edits: &[],
    setup: &[],
};

const CAPSULE: &[&str] = &[COMPOSER, "require", "--dev", "orbel/capsule"];

/// Capsule adds the server to `compose.yaml`, and writes its address and its password. The image has both drivers.
pub const PHP: &[Database] = &[
    Database {
        url: None,
        setup: &[CAPSULE, &["php", "orbel", "capsule", "install", "--with=postgres"]],
        ..POSTGRES
    },
    Database {
        url: None,
        setup: &[CAPSULE, &["php", "orbel", "capsule", "install", "--with=mysql"]],
        ..MYSQL
    },
];

const GO_FILE: &str = "bootstrap/app.go";
const GO_SQLITE: &str = "\"modernc.org/sqlite\" // The SQLite driver of DATABASE_URL=sqlite:...;";

/// `gofmt` sorts the imports.
pub const GO: &[Database] = &[
    Database {
        edits: &[Edit {
            file: GO_FILE,
            from: GO_SQLITE,
            to: "\"github.com/jackc/pgx/v5/stdlib\" // The driver of DATABASE_URL=postgres:...;",
        }],
        setup: &[
            &["go", "get", "github.com/jackc/pgx/v5"],
            &["go", "mod", "tidy"],
            &["gofmt", "-w", GO_FILE],
        ],
        ..POSTGRES
    },
    Database {
        edits: &[Edit {
            file: GO_FILE,
            from: GO_SQLITE,
            to: "\"github.com/go-sql-driver/mysql\" // The driver of DATABASE_URL=mysql:...;",
        }],
        setup: &[
            &["go", "get", "github.com/go-sql-driver/mysql"],
            &["go", "mod", "tidy"],
            &["gofmt", "-w", GO_FILE],
        ],
        ..MYSQL
    },
];

const NODE_FILE: &str = "bootstrap/app.ts";
const NODE_IMPORT: &str = "from '@orbel/framework';";
const NODE_APP: &str = "new App(config)";
const NODE_FORMAT: &[&str] = &[NPM, "exec", "--", "prettier", "--write", NODE_FILE];

pub const NODE: &[Database] = &[
    Database {
        edits: &[
            Edit {
                file: NODE_FILE,
                from: NODE_IMPORT,
                to: "from '@orbel/framework';\nimport { postgres } from '@orbel/framework/postgres';",
            },
            Edit {
                file: NODE_FILE,
                from: NODE_APP,
                to: "new App(config, [postgres])",
            },
        ],
        setup: &[&[NPM, "install", "pg"], NODE_FORMAT],
        ..POSTGRES
    },
    Database {
        // The driver needs it to sign in to a server without TLS, as on this computer.
        url: Some("mysql://user:password@localhost:3306/app?allowPublicKeyRetrieval=true"),
        edits: &[
            Edit {
                file: NODE_FILE,
                from: NODE_IMPORT,
                to: "from '@orbel/framework';\nimport { mysql } from '@orbel/framework/mysql';",
            },
            Edit {
                file: NODE_FILE,
                from: NODE_APP,
                to: "new App(config, [mysql])",
            },
        ],
        setup: &[&[NPM, "install", "mysql2"], NODE_FORMAT],
        ..MYSQL
    },
];

pub const RUST: &[Database] = &[
    Database {
        setup: &[
            &["cargo", "add", "--quiet", "orbel", "--features", "postgres"],
            &["cargo", "add", "--quiet", "orbel-console", "--features", "postgres"],
        ],
        ..POSTGRES
    },
    Database {
        setup: &[
            &["cargo", "add", "--quiet", "orbel", "--features", "mysql"],
            &["cargo", "add", "--quiet", "orbel-console", "--features", "mysql"],
        ],
        ..MYSQL
    },
];

const KOTLIN_FILE: &str = "build.gradle.kts";

/// The skeleton holds the line of each driver as a comment.
pub const KOTLIN: &[Database] = &[
    Database {
        edits: &[Edit {
            file: KOTLIN_FILE,
            from: "// runtimeOnly(\"org.postgresql:",
            to: "runtimeOnly(\"org.postgresql:",
        }],
        ..POSTGRES
    },
    Database {
        edits: &[Edit {
            file: KOTLIN_FILE,
            from: "// runtimeOnly(\"com.mysql:",
            to: "runtimeOnly(\"com.mysql:",
        }],
        ..MYSQL
    },
];
