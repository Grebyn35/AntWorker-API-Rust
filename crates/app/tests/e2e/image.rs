//! The images (OPS-12, OPS-13, OPS-17, OPS-23, OPS-24), and the turns of CPU-heavy work in a
//! container (PLATFORM-060).

use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
    process::{Command, Output},
};

use serde_json::Value;

use crate::{
    docker::{Container, Entry, compose, docker, lossy, postgres_network},
    images::Pushed,
    support::{TestDatabase, http_request},
};

/// The port `serve` binds in the container.
pub const PORT: u16 = 8080;

/// The API's image under test, which a container on this machine runs.
pub struct Image {
    reference: String,
    platform: String,
}

impl Image {
    pub fn pushed() -> Self {
        let image = Pushed::api();
        Self {
            reference: image.on_host(),
            platform: image.platform().to_owned(),
        }
    }

    /// The arguments of `docker run` that every container of the image takes: its platform, the
    /// network it reaches Postgres on, a root filesystem it can't write to, and `env`.
    fn arguments<'a>(&'a self, network: &'a str, env: &'a [String]) -> Vec<&'a str> {
        let mut arguments = vec![
            "--platform",
            &self.platform,
            "--network",
            network,
            "--read-only",
        ];
        for setting in env {
            arguments.extend(["--env", setting]);
        }
        arguments
    }

    /// Runs the subcommand `command` in a container of the image until it exits.
    pub fn run(&self, network: &str, env: &[String], command: &str) -> Output {
        Command::new("docker")
            .args(["run", "--rm"])
            .args(self.arguments(network, env))
            .args([&self.reference, command])
            .output()
            .expect("run the image")
    }

    /// Starts `serve` in a container of the image, with its port published on 127.0.0.1.
    pub fn serve(&self, network: &str, env: &[String]) -> Container {
        self.serve_with(network, env, &[])
    }

    /// Starts `serve` as `serve` does, with `options` of `docker run`, such as a CPU limit.
    pub fn serve_with(&self, network: &str, env: &[String], options: &[&str]) -> Container {
        let published = format!("127.0.0.1::{PORT}");
        let mut arguments = self.arguments(network, env);
        arguments.extend(options);
        arguments.extend(["--publish", &published, &self.reference, "serve"]);
        Container::start(&arguments)
    }
}

/// The settings of a container of the image, which reaches `database` on the tests' Postgres, as
/// `postgres-tests` on Compose's network: those of image.env, which the load test's replica
/// shares, with the port it binds, an HMAC key and an encryption key that only the tests use,
/// each 32 bytes of 7, and the database's.
pub fn settings(database: &TestDatabase) -> Vec<String> {
    settings_on("postgres-tests", database.name())
}

/// `settings`'s, for the database `name` on the Postgres server that Compose's network names
/// `host`.
fn settings_on(host: &str, name: &str) -> Vec<String> {
    let mut settings: Vec<String> = include_str!("image.env")
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(str::to_owned)
        .collect();
    settings.extend([
        format!("LISTEN_ADDR=0.0.0.0:{PORT}"),
        "HMAC_KEY=BwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwc=".to_owned(),
        "ENCRYPTION_KEYS=1:BwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwc=".to_owned(),
    ]);
    for setting in ["DATABASE_ADMIN_URL", "DATABASE_OWNER_URL", "DATABASE_URL"] {
        let mut url = url::Url::parse(&std::env::var(setting).expect(setting)).expect(setting);
        url.set_host(Some(host)).expect("a host");
        url.set_port(Some(5432)).expect("a port");
        url.set_path(name);
        settings.push(format!("{setting}={url}"));
    }
    settings
}

/// `settings` for `bootstrap` on the tests' Postgres server, in the test environment: the server
/// holds every test's database, which share the roles by design, and in production `bootstrap`
/// refuses a server that holds another database of the roles (PLATFORM-003).
pub fn on_the_tests_server(settings: &[String]) -> Vec<String> {
    settings
        .iter()
        .map(|setting| match setting.as_str() {
            "ENVIRONMENT=production" => "ENVIRONMENT=test".to_owned(),
            _ => setting.clone(),
        })
        .collect()
}

#[tokio::test]
async fn ops_13_bootstrap_migrate_and_serve_run_from_one_image_as_a_non_root_user_on_a_read_only_root()
 {
    let image = Image::pushed();
    let database = TestDatabase::empty().await;
    let network = postgres_network();
    let settings = settings(&database);

    let bootstrap = database
        .with_roles_locked(async {
            image.run(&network, &on_the_tests_server(&settings), "bootstrap")
        })
        .await;
    let migrate = image.run(&network, &settings, "migrate");
    let server = image.serve(&network, &settings);
    let health = server.health();
    let capabilities = http_request(server.address(PORT), "GET", "/v1/capabilities", &[])
        .await
        .expect("an answer");

    assert!(bootstrap.status.success(), "{}", lossy(&bootstrap));
    assert!(migrate.status.success(), "{}", lossy(&migrate));
    assert_eq!(health, "healthy", "{}", server.logs());
    assert!(capabilities.starts_with("HTTP/1.1 200 "), "{capabilities}");
    assert_eq!(server.inspect("{{.Config.User}}"), "65532:65532");
    assert_eq!(server.inspect("{{.HostConfig.ReadonlyRootfs}}"), "true");
}

#[tokio::test]
async fn platform_003_in_production_bootstrap_refuses_a_server_with_a_database_that_app_owns() {
    let image = Image::pushed();
    let network = postgres_network();
    // A Postgres server of the test's own, which no other test's database shares: on the tests'
    // server, a database that `app` owns would fail each connection there as `app`, whose check
    // of the role reads what it owns anywhere on the server (DATA-13).
    let host = format!("platform-003-{}", std::process::id());
    let password = "platform-003";
    let server = Container::start(&[
        "--network",
        &network,
        "--network-alias",
        &host,
        "--memory",
        "512m",
        "--env",
        &format!("POSTGRES_PASSWORD={password}"),
        "--env",
        "POSTGRES_DB=api",
        // Over TCP, which the image's first start, as it creates the database, doesn't listen on.
        "--health-cmd",
        "pg_isready --host 127.0.0.1 --username postgres --dbname api",
        "--health-interval",
        "1s",
        "--health-retries",
        "60",
        &compose(&["config", "--images", "postgres-tests"]),
    ]);
    assert_eq!(server.health(), "healthy", "{}", server.logs());
    let admin = format!("DATABASE_ADMIN_URL=postgres://postgres:{password}@{host}:5432/api");
    let settings: Vec<String> = settings_on(&host, "api")
        .into_iter()
        .map(|setting| {
            if setting.starts_with("DATABASE_ADMIN_URL=") {
                admin.clone()
            } else {
                setting
            }
        })
        .collect();
    let first = image.run(&network, &settings, "bootstrap");
    assert!(first.status.success(), "{}", lossy(&first));
    docker(&[
        "exec",
        server.id(),
        "psql",
        "--username",
        "postgres",
        "--dbname",
        "api",
        "--command",
        "CREATE DATABASE app_owns OWNER app",
    ]);

    let refused = image.run(&network, &settings, "bootstrap");

    assert!(!refused.status.success(), "{}", lossy(&refused));
    assert!(
        lossy(&refused).contains("the database server holds app_owns,"),
        "{}",
        lossy(&refused)
    );
}

#[tokio::test]
async fn platform_060_serve_takes_a_turn_per_whole_processor_of_its_limit_or_per_processor_it_may_use_and_at_least_one()
 {
    let image = Image::pushed();
    let database = TestDatabase::empty().await;
    let network = postgres_network();
    let settings = settings(&database);
    let bootstrap = database
        .with_roles_locked(async {
            image.run(&network, &on_the_tests_server(&settings), "bootstrap")
        })
        .await;
    assert!(bootstrap.status.success(), "{}", lossy(&bootstrap));
    let migrate = image.run(&network, &settings, "migrate");
    assert!(migrate.status.success(), "{}", lossy(&migrate));

    // A limit of 1.5 processors, rounded down; one of half a processor, at least one; and no
    // limit, on the two processors the container may run on.
    for (options, turns) in [
        (["--cpus", "1.5"], 1),
        (["--cpus", "0.5"], 1),
        (["--cpuset-cpus", "0-1"], 2),
    ] {
        let server = image.serve_with(&network, &settings, &options);
        let health = server.health();
        let logs = server.logs();
        let logged = logs
            .lines()
            .filter_map(|line| serde_json::from_str::<Value>(line).ok())
            .find(|line| line["message"] == "CPU-heavy work takes turns");

        assert_eq!(health, "healthy", "{logs}");
        assert_eq!(
            logged.map(|line| line["workers.turns"].clone()),
            Some(turns.into()),
            "{options:?}: {logs}"
        );
    }
}

#[test]
fn ops_17_the_postgres_image_holds_the_authorities_that_a_bucket_s_certificate_is_checked_against()
{
    let image = Pushed::postgres();
    let compose = include_str!("../../../../deploy/compose.yaml");
    let authorities = compose
        .split("${BACKUP_CA_FILE:-")
        .nth(1)
        .and_then(|rest| rest.split('}').next())
        .expect("the authorities BACKUP_CA_FILE names by default");

    let output = Command::new("docker")
        .args(["run", "--rm", "--platform", image.platform()])
        .args(["--entrypoint", "grep", &image.on_host()])
        .args(["--count", "BEGIN CERTIFICATE", authorities])
        .output()
        .expect("run docker");

    let certificates: usize = String::from_utf8_lossy(&output.stdout)
        .trim()
        .parse()
        .unwrap_or(0);
    assert!(certificates > 100, "{authorities}: {}", lossy(&output));
}

/// The files of `entries`, each by its path, with its bytes.
fn files(entries: &[Entry]) -> BTreeMap<&str, &Vec<u8>> {
    entries
        .iter()
        .filter(|entry| !entry.directory)
        .map(|entry| (entry.path.as_str(), &entry.bytes))
        .collect()
}

/// The paths of `entries` that not every user may read: a directory whose mode lacks a bit of
/// 0o555, which lets every user list and enter it, and a file whose mode lacks one of 0o444.
fn closed(entries: &[Entry]) -> Vec<&str> {
    entries
        .iter()
        .filter(|entry| {
            let open = if entry.directory { 0o555 } else { 0o444 };
            entry.mode & open != open
        })
        .map(|entry| entry.path.as_str())
        .collect()
}

/// A block of the image's `/licenses/crates.txt`, as `about.hbs` writes one: the identifier of
/// its license, whether its text is the license's standard text, and its crates, each as its
/// name, a space and its version.
struct Block {
    license: String,
    standard: bool,
    crates: Vec<String>,
}

/// The blocks of `text`, the image's `/licenses/crates.txt`. A block starts with a line that holds
/// its license's identifier between `==== ` and ` ====`; its third line says where its text is
/// from, and the lines after `Crates:`, up to the first empty one, name its crates.
fn blocks(text: &str) -> Vec<Block> {
    let mut blocks = Vec::new();
    let mut lines = text.lines();
    while let Some(line) = lines.next() {
        let Some(license) = line
            .strip_prefix("==== ")
            .and_then(|rest| rest.strip_suffix(" ===="))
        else {
            continue;
        };
        let source = lines.nth(1);
        assert!(
            matches!(
                source,
                Some("Text: a file of the crate's" | "Text: the license's standard text")
            ),
            "the block of {license} says of its text: {source:?}"
        );
        let standard = source == Some("Text: the license's standard text");
        assert_eq!(lines.next(), Some("Crates:"), "the block of {license}");
        blocks.push(Block {
            license: license.to_owned(),
            standard,
            crates: lines
                .by_ref()
                .take_while(|line| !line.is_empty())
                .map(|line| line.trim().to_owned())
                .collect(),
        });
    }
    blocks
}

/// The crates from a registry that the image's binary is built from, each as its name, a space
/// and its version: those that `cargo tree` lists as normal and build dependencies of `app` for
/// the image's two targets, but the workspace's own, the packages of `Cargo.lock` that name no
/// source. Cargo reads the packages that `just e2e` fetched, and reaches no registry (TEST-06).
fn built_from() -> BTreeSet<String> {
    let own: BTreeSet<String> = include_str!("../../../../Cargo.lock")
        .split("[[package]]")
        .filter(|package| !package.lines().any(|line| line.starts_with("source = ")))
        .filter_map(|package| {
            let value = |key: &str| {
                package
                    .lines()
                    .find_map(|line| line.strip_prefix(key)?.strip_suffix('"'))
            };
            Some(format!(
                "{} {}",
                value("name = \"")?,
                value("version = \"")?
            ))
        })
        .collect();
    let listed = Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()))
        .args(["tree", "--locked", "--offline", "--package", "app"])
        .args(["--edges", "normal,build", "--prefix", "none"])
        .args(["--target", "x86_64-unknown-linux-musl"])
        .args(["--target", "aarch64-unknown-linux-musl"])
        .args(["--format", "{p}"])
        .output()
        .expect("run cargo tree");
    assert!(
        listed.status.success(),
        "run `just e2e`, which fetches the crates of the image's targets: {}",
        lossy(&listed)
    );
    String::from_utf8_lossy(&listed.stdout)
        .lines()
        .filter_map(|line| {
            let mut words = line.split(' ');
            Some(format!(
                "{} {}",
                words.next()?,
                words.next()?.strip_prefix('v')?
            ))
        })
        .filter(|listed| !own.contains(listed))
        .collect()
}

/// The license files of `crates/app/data/`, those whose names end in `.LICENSE`, each with its
/// name and its bytes.
#[expect(
    clippy::disallowed_methods,
    reason = "tests may block, each on a runtime of its own (CODE-05)"
)]
fn data_licenses() -> Vec<(String, Vec<u8>)> {
    std::fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("data"))
        .expect("crates/app/data")
        .map(|entry| entry.expect("an entry of crates/app/data").path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "LICENSE")
        })
        .map(|path| {
            let name = path.file_name().expect("a file's name").to_string_lossy();
            (
                name.into_owned(),
                std::fs::read(&path).expect("a license file"),
            )
        })
        .collect()
}

/// The identifiers of the licenses that `library`, the toolchain's `COPYRIGHT-library.html`, names
/// for the standard library's own files: the words of each `License:` line between its headings
/// with the IDs `in-tree-files` and `out-of-tree-dependencies`, without their parentheses, but
/// `OR`, `AND` and `WITH`.
fn library_licenses(library: &str) -> BTreeSet<&str> {
    library
        .split("id=\"in-tree-files\"")
        .nth(1)
        .and_then(|rest| rest.split("id=\"out-of-tree-dependencies\"").next())
        .expect("the section of the library's own files")
        .split("<b>License:</b>")
        .skip(1)
        .filter_map(|rest| rest.split('<').next())
        .flat_map(|expression| expression.split([' ', '(', ')']))
        .filter(|word| !matches!(*word, "" | "OR" | "AND" | "WITH"))
        .collect()
}

#[test]
fn ops_23_the_image_holds_the_license_texts_of_what_its_binary_is_built_from() {
    let image = Pushed::api();
    let built_from = built_from();

    // The image holds no shell to read a file with: `docker cp` reads the files of a container
    // that printed the binary's help and ended.
    let container = Container::start(&["--platform", image.platform(), &image.on_host(), "--help"]);
    let entries = container.entries("/licenses");
    let files = files(&entries);
    let closed = closed(&entries);
    assert!(closed.is_empty(), "not every user may read {closed:?}");

    let crates = files
        .get("licenses/crates.txt")
        .map(|bytes| String::from_utf8_lossy(bytes))
        .expect("/licenses/crates.txt");
    let blocks = blocks(&crates);
    let named: BTreeSet<&str> = blocks
        .iter()
        .flat_map(|block| block.crates.iter().map(String::as_str))
        .collect();
    let unnamed: Vec<&String> = built_from
        .iter()
        .filter(|built_from| !named.contains(built_from.as_str()))
        .collect();
    let standard: Vec<(&String, &Vec<String>)> = blocks
        .iter()
        .filter(|block| block.standard && block.license != "Apache-2.0")
        .map(|block| (&block.license, &block.crates))
        .collect();
    assert!(!built_from.is_empty(), "cargo tree lists no crate");
    assert!(unnamed.is_empty(), "no block names {unnamed:?}");
    assert!(
        standard.is_empty(),
        "a standard text stands for a file of the crate's: {standard:?}"
    );
    let library = files
        .get("licenses/rust/COPYRIGHT-library.html")
        .map(|bytes| String::from_utf8_lossy(bytes))
        .expect("/licenses/rust/COPYRIGHT-library.html");
    let licenses = library_licenses(&library);
    assert!(licenses.contains("Apache-2.0"), "{licenses:?}");
    let held = |path: &str| files.get(path).is_some_and(|bytes| !bytes.is_empty());
    for license in licenses {
        let path = format!("licenses/rust/licenses/{license}.txt");
        assert!(held(&path), "{path}: {:?}", files.keys());
    }
    for (name, license) in data_licenses() {
        let path = format!("licenses/data/{name}");
        assert_eq!(
            files.get(path.as_str()),
            Some(&&license),
            "{path}: {:?}",
            files.keys()
        );
    }
    for path in [
        "licenses/zig/LICENSE",
        "licenses/zig/lib/libc/musl/COPYRIGHT",
        "licenses/zig/lib/libunwind/LICENSE.TXT",
    ] {
        assert!(held(path), "{path}: {:?}", files.keys());
    }
}

/// The elements of the array that the line of `toml` that starts with `key` and ` = [` opens, up
/// to the first `]`, each without the double quotes around it. Panics when no line starts so, and
/// on an element that doesn't start and end with a double quote.
fn strings<'toml>(toml: &'toml str, key: &str) -> Vec<&'toml str> {
    let opening = format!("{key} = [");
    let start = toml
        .match_indices(&opening)
        .find(|(index, _)| *index == 0 || toml[..*index].ends_with('\n'))
        .map(|(index, _)| index + opening.len())
        .expect("a line that opens the array");
    toml[start..]
        .split(']')
        .next()
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|element| !element.is_empty())
        .map(|element| {
            element
                .strip_prefix('"')
                .and_then(|rest| rest.strip_suffix('"'))
                .expect("an element between double quotes")
        })
        .collect()
}

#[test]
fn ops_23_about_toml_lists_the_licenses_that_deny_toml_allows_apache_2_0_first() {
    let accepted = strings(include_str!("../../../../about.toml"), "accepted");
    let allowed = strings(include_str!("../../../../deny.toml"), "allow");

    assert_eq!(accepted.first(), Some(&"Apache-2.0"));
    assert_eq!(
        accepted.iter().collect::<BTreeSet<_>>(),
        allowed.iter().collect::<BTreeSet<_>>()
    );
}

#[test]
fn ops_23_a_block_says_whether_its_text_is_the_license_s_standard_text_and_names_its_crates() {
    let blocks = blocks(
        "The license texts.\n\n\
         ==== MIT ====\nMIT License\nText: the license's standard text\nCrates:\n  one 1.0.0\n  \
         two 2.0.0-rc.1\n\nCopyright (c) <year> <copyright holders>\n\n\
         ==== Apache-2.0 ====\nApache License 2.0\nText: a file of the crate's\nCrates:\n  \
         three 0.3.0\n\nCrates:\n  not a crate\n",
    );

    let read: Vec<(&str, bool, Vec<&str>)> = blocks
        .iter()
        .map(|block| {
            (
                block.license.as_str(),
                block.standard,
                block.crates.iter().map(String::as_str).collect(),
            )
        })
        .collect();
    assert_eq!(
        read,
        [
            ("MIT", true, vec!["one 1.0.0", "two 2.0.0-rc.1"]),
            ("Apache-2.0", false, vec!["three 0.3.0"]),
        ]
    );
}

/// The programs of other makers' that the official Postgres image holds outside its Debian
/// packages, each with the directory of the image's `/licenses` that holds the license texts for
/// it (OPS-24).
const OUTSIDE_PACKAGES: [(&str, &str); 4] = [
    (
        "/usr/local/bin/docker-ensure-initdb.sh",
        "docker-library-postgres",
    ),
    (
        "/usr/local/bin/docker-entrypoint.sh",
        "docker-library-postgres",
    ),
    ("/usr/local/bin/gosu", "gosu"),
    ("/usr/sbin/policy-rc.d", "debuerreotype"),
];

/// The paths of the programs of a container of `image` that stand outside its packages: the
/// regular files of the container that have an execute bit, the image's volume among them, but
/// those under `/proc`, `/sys` and `/dev`, which the kernel and Docker mount, and under
/// `/var/lib/dpkg/`, which holds dpkg's own records, whose paths no list of a package's files in
/// `/var/lib/dpkg/info/` names; but `/.dockerenv`, which Docker writes in each container, and the
/// programs of `deploy/postgres/bin/`, which the Dockerfile copies into `/usr/local/bin/`.
#[expect(
    clippy::disallowed_methods,
    reason = "tests may block, each on a runtime of its own (CODE-05)"
)]
fn outside_packages(image: &Pushed) -> BTreeSet<String> {
    let own: BTreeSet<String> =
        std::fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../deploy/postgres/bin"))
            .expect("deploy/postgres/bin")
            .map(|entry| {
                let name = entry.expect("an entry of deploy/postgres/bin").file_name();
                format!("/usr/local/bin/{}", name.to_string_lossy())
            })
            .collect();
    let output = Command::new("docker")
        .args(["run", "--rm", "--platform", image.platform()])
        .args(["--entrypoint", "sh", &image.on_host(), "-c"])
        .arg(
            "cat /var/lib/dpkg/info/*.list | sort -u > /tmp/listed \
             && find / \\( -path /proc -o -path /sys -o -path /dev \\) -prune \
             -o -type f -perm /0111 ! -path '/var/lib/dpkg/*' -print | sort \
             | comm -23 - /tmp/listed",
        )
        .output()
        .expect("run docker");
    assert!(output.status.success(), "{}", lossy(&output));
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter(|path| *path != "/.dockerenv" && !own.contains(*path))
        .map(str::to_owned)
        .collect()
}

/// The version of Go that compiled `binary`, such as `go1.24.6`, and the modules that it records,
/// each as its path, `@` and its version, such as `golang.org/x/sys@v0.1.0`. They stand in the
/// build information that Go 1.18 and later write: after the 14 bytes `\xff Go buildinf:`, a byte
/// of flags at offset 15, whose bit of value 2 says that two strings follow from offset 32, each
/// after its length as an unsigned varint. The second, but its first and last 16 bytes, holds a
/// line for each module, of fields between tabs: `mod` for the main module or `dep` for another,
/// its path and its version. Panics on build information of another form, and on a line that
/// starts with `=>`, of a module that replaces the one before it, which the test doesn't read.
fn go_build(binary: &[u8]) -> (String, Vec<String>) {
    let start = binary
        .windows(14)
        .position(|window| window == b"\xff Go buildinf:")
        .expect("the build information of a program of Go");
    let information = &binary[start..];
    assert!(
        information.get(15).is_some_and(|flags| flags & 2 != 0),
        "the build information of a program of Go 1.18 or later"
    );
    let mut rest = information.get(32..).unwrap_or_default();
    let version = String::from_utf8_lossy(varint_string(&mut rest)).into_owned();
    let lines = varint_string(&mut rest);
    let lines = String::from_utf8_lossy(
        lines
            .get(16..lines.len().saturating_sub(16))
            .expect("the lines of the modules"),
    );
    let mut modules = Vec::new();
    for line in lines.lines() {
        let fields: Vec<&str> = line.split('\t').collect();
        assert_ne!(
            fields.first(),
            Some(&"=>"),
            "the test reads no module that another replaces: {line}"
        );
        if let ["mod" | "dep", path, version, ..] = fields.as_slice() {
            modules.push(format!("{path}@{version}"));
        }
    }
    (version, modules)
}

/// The bytes that follow their length, an unsigned varint, at the start of `rest`, which then
/// starts after them.
fn varint_string<'bytes>(rest: &mut &'bytes [u8]) -> &'bytes [u8] {
    let mut length = 0;
    let mut shift = 0;
    loop {
        let (byte, after) = rest.split_first().expect("a varint");
        *rest = after;
        length |= usize::from(byte & 0x7f) << shift;
        shift += 7;
        if byte & 0x80 == 0 {
            break;
        }
    }
    let (bytes, after) = rest
        .split_at_checked(length)
        .expect("the bytes of a string");
    *rest = after;
    bytes
}

#[test]
fn ops_24_the_postgres_image_holds_the_license_texts_of_the_programs_outside_its_packages() {
    let image = Pushed::postgres();
    let programs: BTreeSet<String> = OUTSIDE_PACKAGES
        .iter()
        .map(|(path, _)| (*path).to_owned())
        .collect();
    assert_eq!(outside_packages(&image), programs);

    let container = Container::start(&[
        "--platform",
        image.platform(),
        "--entrypoint",
        "true",
        &image.on_host(),
    ]);
    let entries = container.entries("/licenses");
    let closed = closed(&entries);
    assert!(closed.is_empty(), "not every user may read {closed:?}");

    let gosu = container.entries("/usr/local/bin/gosu");
    let (go, modules) = go_build(&gosu.first().expect("/usr/local/bin/gosu").bytes);
    let directories: BTreeSet<String> = modules
        .into_iter()
        .chain([go])
        .map(|name| format!("licenses/gosu/{name}"))
        .chain(
            OUTSIDE_PACKAGES
                .iter()
                .filter(|(_, directory)| *directory != "gosu")
                .map(|(_, directory)| format!("licenses/{directory}")),
        )
        .collect();
    let files = files(&entries);
    for directory in &directories {
        let license = format!("{directory}/LICENSE");
        assert!(
            files
                .get(license.as_str())
                .is_some_and(|bytes| !bytes.is_empty()),
            "{license}: {:?}",
            files.keys()
        );
    }
    let elsewhere: Vec<&&str> = files
        .keys()
        .filter(|path| {
            !path
                .rsplit_once('/')
                .is_some_and(|(directory, _)| directories.contains(directory))
        })
        .collect();
    assert!(elsewhere.is_empty(), "no program has {elsewhere:?}");
}

/// Build information as `go_build` reads it: the header of 32 bytes after `prefix`, then
/// `version` and `lines` between the sentinels of 16 bytes, each after its length as a varint.
fn build_information(prefix: &[u8], version: &str, lines: &str) -> Vec<u8> {
    let mut information = prefix.to_vec();
    information.extend(b"\xff Go buildinf:\x08\x02");
    information.extend([0; 16]);
    let sentinel = [0xf9; 16];
    let modules = [&sentinel[..], lines.as_bytes(), &sentinel[..]].concat();
    for string in [version.as_bytes(), modules.as_slice()] {
        let mut length = string.len();
        while length >= 0x80 {
            information.push(u8::try_from(length & 0x7f).expect("seven bits") | 0x80);
            length >>= 7;
        }
        information.push(u8::try_from(length).expect("seven bits"));
        information.extend(string);
    }
    information
}

#[test]
fn ops_24_the_build_information_of_go_gives_the_version_of_go_and_each_module_s_path_and_version() {
    let lines = format!(
        "path\tgithub.com/tianon/gosu\nmod\tgithub.com/tianon/gosu\tv1.19.0\t\n\
         dep\tgolang.org/x/sys\tv0.1.0\th1:kunALQeHf1/185U1i0GOB/fy1IPRDDpuoOOqRReG57U=\n\
         build\tDefaultGODEBUG={}\n",
        "x".repeat(200)
    );

    let (version, modules) = go_build(&build_information(b"\x7fELF", "go1.24.6", &lines));

    assert_eq!(version, "go1.24.6");
    assert_eq!(
        modules,
        ["github.com/tianon/gosu@v1.19.0", "golang.org/x/sys@v0.1.0"]
    );
}

#[test]
#[should_panic(expected = "the test reads no module that another replaces")]
fn ops_24_the_build_information_of_a_module_that_another_replaces_is_refused() {
    let lines = "mod\texample.org/main\tv1.0.0\t\ndep\texample.org/one\tv1.0.0\t\n\
                 =>\texample.org/two\tv2.0.0\th1:x=\n";

    go_build(&build_information(b"", "go1.24.6", lines));
}
