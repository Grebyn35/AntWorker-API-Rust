//! The server the end-to-end tests deploy the reference deployment to: Docker in a container of
//! its own, joined to Compose's network, where it pulls the API's and the deployment's Postgres
//! from the registry that Compose runs (TEST-03), and Docker Hub's images through the mirror that
//! Compose runs (TEST-06). It runs the deployment as a server's Docker would, with the
//! deployment's scripts in its shell, and publishes Caddy's ports on 127.0.0.1.

use std::{
    io::{BufRead, BufReader, Read, Write},
    net::SocketAddr,
    path::Path,
    process::{Child, ChildStdout, Command, Output, Stdio},
    sync::OnceLock,
};

use tokio::sync::SemaphorePermit;

use crate::{
    docker::{Container, compose, curl_image, docker, lossy, postgres_network},
    memory::{self, Turn},
};

/// Where the server holds the release's deployment files, as `just deploy` copies them.
const RELEASE: &str = "/root/release";
/// The deployment's directory on the server.
pub const DEPLOYMENT: &str = "/root/deployment";
/// Where the server holds the ID of the process group of the deploy that `deploy_until` started.
const DEPLOY_GROUP: &str = "/root/deploy-group";
/// The actions of S3 that the server's key pair may take in the stand-in's buckets: read, write,
/// list and delete by name, and read the versions that a bucket keeps, its versioning and its
/// lifecycle. They name neither `s3:DeleteObjectVersion`, `s3:PutBucketVersioning` nor
/// `s3:PutLifecycleConfiguration`, so the stand-in refuses the key pair each (OPS-22).
const SERVER_KEY_ACTIONS: [&str; 12] = [
    "s3:GetObject",
    "s3:GetObjectVersion",
    "s3:PutObject",
    "s3:DeleteObject",
    "s3:ListBucket",
    "s3:ListBucketVersions",
    "s3:GetBucketVersioning",
    "s3:GetLifecycleConfiguration",
    "s3:GetBucketLocation",
    "s3:AbortMultipartUpload",
    "s3:ListMultipartUploadParts",
    "s3:ListBucketMultipartUploads",
];

/// The policy that allows the server's key pair `SERVER_KEY_ACTIONS` in the stand-in's buckets,
/// and nothing else.
fn server_key_policy() -> String {
    let buckets: &[&str] = &["backups"];
    // part: files
    let buckets = &[buckets, &["files"]].concat();
    // end part: files
    let resources: Vec<String> = buckets
        .iter()
        .flat_map(|bucket| {
            [
                format!("arn:aws:s3:::{bucket}"),
                format!("arn:aws:s3:::{bucket}/*"),
            ]
        })
        .collect();
    serde_json::json!({
        "Version": "2012-10-17",
        "Statement": [{"Effect": "Allow", "Action": SERVER_KEY_ACTIONS, "Resource": resources}],
    })
    .to_string()
}

/// Panics on `command`, a command of the server's shell, when its first word, its first run of
/// characters other than white space, is `sleep`, which waits for a time and not for a state
/// (TEST-06).
fn refuse_a_sleep(command: &str) {
    assert!(
        command.split_whitespace().next() != Some("sleep"),
        "{command}: wait for a state, in a loop under a timeout, as `next_second` does"
    );
}

pub struct Server {
    container: Container,
    /// The server of its deployment's managed database, if it has one, which the replicas on the
    /// server connect to. Declared after `container`, so it goes once they have.
    database: Option<Container>,
    /// Its share of the servers' memory, which holds its store and its managed database's
    /// server, or none where the stores are on disk. Declared after `container` and `database`,
    /// as `heavy` is, so both are given back once those containers are gone.
    share: Option<Turn>,
    /// The heavy turn, once its telemetry runs on it (memory.rs).
    heavy: OnceLock<SemaphorePermit<'static>>,
    /// The address its buckets' stand-in answers at, once it has started.
    buckets: OnceLock<String>,
}

/// A deploy that `Server::deploy_until` started and that still runs.
pub struct RunningDeploy {
    child: Child,
    output: BufReader<ChildStdout>,
    /// What it wrote so far, stdout and stderr together.
    written: String,
}

impl RunningDeploy {
    /// Waits until the deploy ends, and returns whether it succeeded, with what it wrote.
    pub fn finish(mut self) -> (bool, String) {
        self.output
            .read_to_string(&mut self.written)
            .expect("read deploy.sh's output");
        let ended = self.child.wait().expect("wait for deploy.sh");
        (ended.success(), self.written)
    }

    /// Sends `signal` to the deploy and every process it started, as Ctrl-C does with `INT` and a
    /// crash with `KILL`, and returns what the deploy wrote once they have all ended.
    pub fn stop(mut self, server: &Server, signal: &str) -> String {
        server.shell_ok(&format!("kill -{signal} -$(cat {DEPLOY_GROUP})"));
        self.output
            .read_to_string(&mut self.written)
            .expect("read deploy.sh's output");
        self.child.wait().expect("wait for deploy.sh");
        // The processes it started may end a moment after it. One that has ended stays listed, as
        // a zombie (Z), until a parent waits for it.
        server.write(
            "/root/deploy-ended.sh",
            &format!(
                "group=$(cat {DEPLOY_GROUP})\n\
                 while cat /proc/[0-9]*/stat 2> /dev/null \\\n\
                 \x20   | awk -v group=\"$group\" '$5 == group && $3 != \"Z\" {{ found = 1 }} END {{ exit !found }}'; do\n\
                 \x20   sleep 1\n\
                 done\n"
            ),
        );
        server.shell_ok("timeout 60 sh /root/deploy-ended.sh");
        self.written
    }
}

impl Drop for Server {
    /// Removes every container on the server through the server's own Docker, before the
    /// server's container goes. Killing the server with the deployment inside would make the
    /// kernel end every process of every container at once before the server's own process can
    /// exit, which on a busy machine takes longer than Docker waits for a container to exit after
    /// its kill, and the removal fails with "did not receive an exit event".
    ///
    /// A test on whose server the memory limit ended a process fails, if nothing failed it
    /// already, and so does one whose removal fails, with what the server's Docker said.
    fn drop(&mut self) {
        let removed = Command::new("docker")
            .args(["exec", self.container.id(), "sh", "-c"])
            .arg("docker ps --all --quiet | xargs -r docker rm --force --volumes > /dev/null")
            .output();
        // A test that panicked already reports its own failure, which a second panic would
        // abort. When the command that failed ran through `shell` or `deploy`, as most of a
        // test's commands on the server do, its output says why (`explained`).
        if std::thread::panicking() {
            return;
        }
        // What the memory limit ended comes first: when it is the server itself, the removal
        // fails too.
        let out_of_memory = self.out_of_memory();
        assert!(
            out_of_memory.is_none(),
            "{}",
            out_of_memory.unwrap_or_default()
        );
        let removed = removed.expect("run docker exec");
        assert!(
            removed.status.success(),
            "remove the containers on the server: {}",
            lossy(&removed)
        );
    }
}

impl Server {
    /// Starts a server, waits until its Docker answers, and copies the repository's deployment
    /// files to it. Where the servers keep their stores in memory, it first waits for a share.
    pub fn start() -> Self {
        Self::with_share(memory::shares().map(|shares| shares.take(1)))
    }

    /// Starts two servers, as `start` does, with both their shares taken at once, for a test
    /// whose second server runs beside its first.
    pub fn start_two() -> (Self, Self) {
        match memory::shares().map(|shares| shares.take(2)) {
            Some(shares) => {
                let (first, second) = shares.split_one();
                (
                    Self::with_share(Some(first)),
                    Self::with_share(Some(second)),
                )
            }
            None => (Self::with_share(None), Self::with_share(None)),
        }
    }

    fn with_share(share: Option<Turn>) -> Self {
        let image = compose(&["config", "--images", "server"]);
        let network = postgres_network();
        let limit = format!("{}m", memory::SERVER_MIB);
        let mut args = Vec::new();
        if share.is_some() {
            // No swap either: what the store holds stays in memory.
            args.extend([
                "--memory",
                &limit,
                "--memory-swap",
                &limit,
                "--mount",
                "type=tmpfs,destination=/var/lib/docker",
            ]);
        }
        args.extend([
            "--privileged",
            "--network",
            &network,
            "--publish",
            "127.0.0.1::80",
            "--publish",
            "127.0.0.1::443",
            "--health-cmd",
            "docker info",
            "--health-interval",
            "5s",
            "--health-start-period",
            "120s",
            "--health-start-interval",
            "1s",
            "--health-retries",
            "3",
            // Docker Hub's images come from the mirror, whose store `just e2e` filled, and Docker
            // Hub itself is out of reach (TEST-06).
            "--add-host",
            "registry-1.docker.io:127.0.0.1",
            // No name outside the test environment resolves on the server, for its Docker or its
            // containers, so none reaches outside it (TEST-06). Compose's names still resolve,
            // through Docker's own resolver.
            "--dns",
            "127.0.0.1",
            &image,
            // Docker listens only on its socket. Named with its own arguments, dockerd gets no
            // listener from the image's entrypoint, which otherwise adds a TCP one without TLS,
            // for which dockerd delays its start by 15 seconds.
            "dockerd",
            "--host=unix:///var/run/docker.sock",
            "--insecure-registry=registry:5000",
            "--registry-mirror=http://mirror:5000",
        ]);
        let container = Container::start(&args);
        assert_eq!(container.health(), "healthy", "{}", container.logs());
        let deploy = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../deploy/.");
        docker(&[
            "cp",
            &deploy.to_string_lossy(),
            &format!("{}:{RELEASE}", container.id()),
        ]);
        Self {
            container,
            database: None,
            share,
            heavy: OnceLock::new(),
            buckets: OnceLock::new(),
        }
    }

    // part: files
    /// Gives the deployment's scanner one signature, which names the EICAR test file, in the
    /// volume where a deploy's scanner keeps ClamAV's, as Compose would create it: its freshclam
    /// reaches no mirror from the server, so the scanner starts with that one (the files spec's
    /// "Scanning").
    pub fn seed_signatures(&self) {
        let image = compose(&[
            "--file",
            "../../deploy/scanner/compose.yaml",
            "config",
            "--images",
            "scanner",
        ]);
        self.shell_ok(&format!(
            "set -e
            docker volume create --label com.docker.compose.project=deployment \
                --label com.docker.compose.volume=scanner-signatures deployment_scanner-signatures > /dev/null
            docker run --rm --quiet --user clamav --volume deployment_scanner-signatures:/var/lib/clamav \
                --volume {RELEASE}/scanner/eicar.ndb:/eicar.ndb:ro --entrypoint cp {image} /eicar.ndb /var/lib/clamav/"
        ));
    }
    // end part: files

    /// Waits for the heavy turn, unless the server holds it already, and raises its memory
    /// limit by the turn's reserve (memory.rs). Its test then holds no other turn it waits on.
    pub async fn take_the_heavy_turn(&self) {
        if self.heavy.get().is_some() {
            return;
        }
        let turn = memory::HEAVY
            .acquire()
            .await
            .expect("the heavy turn stays open");
        if self.share.is_some() {
            let limit = format!("{}m", memory::SERVER_MIB + memory::HEAVY_MIB);
            docker(&[
                "update",
                "--memory",
                &limit,
                "--memory-swap",
                &limit,
                self.container.id(),
            ]);
        }
        let held = self.heavy.set(turn);
        assert!(held.is_ok(), "the server takes the heavy turn once");
    }

    /// Writes `contents` to the file at `path` on the server.
    pub fn write(&self, path: &str, contents: &str) {
        let mut child = Command::new("docker")
            .args(["exec", "--interactive", self.container.id(), "sh", "-c"])
            .arg("mkdir -p \"$(dirname \"$1\")\" && cat > \"$1\"")
            .args(["sh", path])
            .stdin(Stdio::piped())
            .spawn()
            .expect("run docker exec");
        child
            .stdin
            .take()
            .expect("its input")
            .write_all(contents.as_bytes())
            .expect("write the file");
        assert!(
            child.wait().expect("wait for docker exec").success(),
            "write {path}"
        );
    }

    /// Runs `command` in the server's shell, once `refuse_a_sleep` has taken it.
    pub fn shell(&self, command: &str) -> Output {
        refuse_a_sleep(command);
        self.explained(
            Command::new("docker")
                .args(["exec", self.container.id(), "sh", "-c", command])
                .output()
                .expect("run docker exec"),
        )
    }

    /// `output`, with a line added to what it wrote on stderr when it failed after the server's
    /// memory limit ended a process on it.
    fn explained(&self, mut output: Output) -> Output {
        if !output.status.success()
            && let Some(reason) = self.out_of_memory()
        {
            output.stderr.extend(format!("\n{reason}").bytes());
        }
        output
    }

    /// What the server's memory limit ended, if it ended anything: a process on the server, once
    /// its usage reached the limit, which the kernel counts in the server's own cgroup apart from
    /// the limits of the containers on it, or the server itself, which Docker records. A server
    /// whose store is on disk has no limit.
    fn out_of_memory(&self) -> Option<String> {
        self.share.as_ref()?;
        let id = self.container.id();
        let read = |args: &[&str]| {
            Command::new("docker")
                .args(args)
                .output()
                .ok()
                .filter(|output| output.status.success())
                .map(|output| String::from_utf8_lossy(&output.stdout).into_owned())
        };
        let limit = read(&["inspect", "--format", "{{.HostConfig.Memory}}", id])?;
        let limit = limit.trim();
        let ended = match read(&["exec", id, "cat", "/sys/fs/cgroup/memory.events.local"]) {
            Some(events) => events
                .lines()
                .find_map(|line| line.strip_prefix("oom "))
                .is_some_and(|count| count.trim() != "0"),
            None => read(&["inspect", "--format", "{{.State.OOMKilled}}", id])
                .is_some_and(|killed| killed.trim() == "true"),
        };
        ended.then(|| {
            format!(
                "the server's memory limit of {limit} bytes, which crates/app/tests/e2e/memory.rs \
                 sets (ADR-0084), ended a process on it"
            )
        })
    }

    /// Whether the server keeps its store in memory, as its managed database's server then does.
    pub fn in_memory(&self) -> bool {
        self.share.is_some()
    }

    /// Keeps `database`, the server of its deployment's managed database, until the server goes.
    pub fn hold_database(&mut self, database: Container) {
        assert!(
            self.database.is_none(),
            "one managed database for each server"
        );
        self.database = Some(database);
    }

    /// The server of its deployment's managed database, if it has one.
    pub fn database(&self) -> Option<&Container> {
        self.database.as_ref()
    }

    /// Runs `command` in the server's shell, and returns what it wrote on stdout, trimmed. Panics
    /// with what it wrote if it fails.
    pub fn shell_ok(&self, command: &str) -> String {
        let output = self.shell(command);
        assert!(output.status.success(), "{command}: {}", lossy(&output));
        String::from_utf8_lossy(&output.stdout).trim().to_owned()
    }

    /// Waits until the server's clock shows a later second than the one it shows now, so that
    /// what a stand-in on the server stamps next, to the second, is later than what it stamped
    /// before: a state that the server reaches on its own, which a loop in its shell reads,
    /// under a timeout (TEST-06).
    pub fn next_second(&self) {
        self.shell_ok(
            "timeout 30 sh -c 'shown=$(date +%s); \
             until [ \"$(date +%s)\" -gt \"$shown\" ]; do sleep 0.1; done'",
        );
    }

    /// Runs the release's deploy.sh with `args`, as `just deploy` does.
    pub fn deploy(&self, args: &[&str]) -> Output {
        self.explained(
            Command::new("docker")
                .args(["exec", "--env", &format!("DEPLOYMENT={DEPLOYMENT}")])
                .args([self.container.id(), "sh", &format!("{RELEASE}/deploy.sh")])
                .args(args)
                .output()
                .expect("run deploy.sh"),
        )
    }

    /// Starts the release's deploy.sh with `args`, as `deploy` does, and returns once it writes a
    /// line that contains `line`, for the test to stop it there.
    pub fn deploy_until(&self, args: &[&str], line: &str) -> RunningDeploy {
        // The process that docker exec starts leads a process group of its own, which deploy.sh,
        // in its place, and every process it starts belong to.
        let mut child = Command::new("docker")
            .args(["exec", "--env", &format!("DEPLOYMENT={DEPLOYMENT}")])
            .args([self.container.id(), "sh", "-c"])
            .arg(format!(
                "echo $$ > {DEPLOY_GROUP} && exec sh {RELEASE}/deploy.sh \"$@\" 2>&1"
            ))
            .arg("sh")
            .args(args)
            .stdout(Stdio::piped())
            .spawn()
            .expect("run deploy.sh");
        let mut output = BufReader::new(child.stdout.take().expect("its output"));
        let mut written = String::new();
        loop {
            let start = written.len();
            let read = output
                .read_line(&mut written)
                .expect("read deploy.sh's output");
            assert!(
                read > 0,
                "deploy.sh ended before it wrote {line:?}: {written}"
            );
            if written[start..].contains(line) {
                break;
            }
        }
        RunningDeploy {
            child,
            output,
            written,
        }
    }

    /// What a service of the deployment's telemetry answers to `url`, such as Tempo's or Loki's
    /// API, once its answer holds `text`, asked from the network of the deployment's stack every
    /// two seconds, under a timeout of three minutes: the collector decides on a trace 15 seconds
    /// after its first span arrived (OBS-08). Panics with the last answer if none holds `text`.
    pub fn telemetry_once_it_holds(&self, url: &str, text: &str) -> String {
        let curl = curl_image();
        self.write(
            "/root/telemetry-answer.sh",
            &format!(
                "while :; do\n\
                 \x20   answer=$(docker run --rm --quiet --network deployment_stack {curl} --silent '{url}') || true\n\
                 \x20   printf '%s' \"$answer\" > /root/telemetry-answer\n\
                 \x20   case $answer in *\"{text}\"*) exit 0 ;; esac\n\
                 \x20   sleep 2\n\
                 done\n"
            ),
        );
        self.shell_ok(
            "timeout 180 sh /root/telemetry-answer.sh; held=$?; \
             cat /root/telemetry-answer 2> /dev/null; exit $held",
        )
    }

    /// The IDs of the running containers of the deployment's service `service`.
    pub fn running(&self, service: &str) -> Vec<String> {
        self.shell_ok(&format!(
            "docker ps --quiet --filter label=com.docker.compose.project=deployment \
             --filter label=com.docker.compose.service={service} --filter status=running"
        ))
        .lines()
        .map(str::to_owned)
        .collect()
    }

    /// The certificate of the authority that signs Caddy's certificates for names under
    /// `localhost`, which the tests trust.
    pub fn caddy_root(&self) -> String {
        self.shell_ok(
            "docker exec deployment-caddy-1 cat /data/caddy/pki/authorities/local/root.crt",
        )
    }

    /// The address on this machine at which the server's port `port` is published.
    pub fn address(&self, port: u16) -> SocketAddr {
        self.container.address(port)
    }

    /// Copies the directories `secrets` and `certs` of the deployment's directory to the same
    /// place on `other`.
    pub fn copy_secrets_and_certs_to(&self, other: &Server) {
        for path in ["secrets", "certs"] {
            let mut from = Command::new("docker")
                .args([
                    "cp",
                    &format!("{}:{DEPLOYMENT}/{path}", self.container.id()),
                    "-",
                ])
                .stdout(Stdio::piped())
                .spawn()
                .expect("run docker cp");
            let to = Command::new("docker")
                .args(["cp", "-", &format!("{}:{DEPLOYMENT}", other.container.id())])
                .stdin(from.stdout.take().expect("its output"))
                .status()
                .expect("run docker cp");
            assert!(
                from.wait().expect("wait for docker cp").success() && to.success(),
                "copy {path}"
            );
        }
    }

    /// Starts the stand-in for a managed observability backend on the server: a collector that
    /// receives OTLP over HTTPS on the server's own address, port 4319, with a certificate from
    /// an authority of the test's own, which the deployment trusts as
    /// certs/managed-otlp-ca.crt, admits only the user `e2e` with the token the deployment holds,
    /// and writes what it receives to /root/backend/out/telemetry.json. Returns the deployment's
    /// settings for it.
    pub fn start_otlp_backend(&self) -> Vec<(String, String)> {
        // From the file development and the deployment share, where the collector depends on no
        // other service whose image the listing would add.
        let image = compose(&[
            "--file",
            "../../deploy/observability/compose.yaml",
            "config",
            "--images",
            "collector",
        ]);
        let address = self.issue_certificate("/root/backend", "e2e-backend-authority");
        self.write(
            "/root/backend/config.yaml",
            "extensions:\n  basicauth/server:\n    htpasswd:\n      inline: e2e:the-backend-token\n\
             receivers:\n  otlp:\n    protocols:\n      http:\n        endpoint: 0.0.0.0:4318\n        \
             tls:\n          cert_file: /backend/server.crt\n          key_file: /backend/server.key\n        \
             auth:\n          authenticator: basicauth/server\n\
             exporters:\n  file:\n    path: /backend/out/telemetry.json\n\
             service:\n  extensions: [basicauth/server]\n  pipelines:\n    \
             traces:\n      receivers: [otlp]\n      exporters: [file]\n    \
             logs:\n      receivers: [otlp]\n      exporters: [file]\n    \
             metrics:\n      receivers: [otlp]\n      exporters: [file]\n",
        );
        self.write(
            &format!("{DEPLOYMENT}/secrets/managed_otlp_token"),
            "the-backend-token",
        );
        self.shell_ok(&format!(
            "set -e
            cd /root/backend
            mkdir -p out && chmod 777 out
            mkdir -p {DEPLOYMENT}/certs
            cp ca.crt {DEPLOYMENT}/certs/managed-otlp-ca.crt
            docker run --detach --quiet --name backend --publish 4319:4318 --volume /root/backend:/backend {image} \
                --config=/backend/config.yaml > /dev/null"
        ));
        [
            ("MANAGED_OTLP_ENDPOINT", format!("https://{address}:4319")),
            ("MANAGED_OTLP_USER", "e2e".to_owned()),
        ]
        .into_iter()
        .map(|(name, value)| (name.to_owned(), value))
        .collect()
    }

    /// Starts the stand-in for a managed backend's Grafana on the server: the Grafana that the
    /// self-hosted stack runs, serving HTTPS on the server's own address, port 3443, with a
    /// certificate from an authority of the test's own, which the deployment trusts as
    /// certs/managed-grafana-ca.crt, and with data sources under Grafana Cloud's uids. Writes the
    /// token of a service account with the Admin role, which the import signs in with, and
    /// returns the deployment's setting for it. It first takes the heavy turn, for Grafana's
    /// image.
    pub async fn start_managed_grafana(&self) -> Vec<(String, String)> {
        self.take_the_heavy_turn().await;
        let image = compose(&[
            "--file",
            "../../deploy/observability/compose.yaml",
            "config",
            "--images",
            "grafana",
        ]);
        let address = self.issue_certificate("/root/grafana", "e2e-grafana-authority");
        self.write(
            "/root/grafana/datasources/datasources.yaml",
            "apiVersion: 1\ndatasources:\n\
             \x20 - {name: prom, uid: grafanacloud-prom, type: prometheus, url: http://127.0.0.1:9090, isDefault: true}\n\
             \x20 - {name: logs, uid: grafanacloud-logs, type: loki, url: http://127.0.0.1:3100}\n\
             \x20 - {name: traces, uid: grafanacloud-traces, type: tempo, url: http://127.0.0.1:3200}\n",
        );
        // Grafana's first start migrates its database, whose every step waits for the disk; the
        // stand-in keeps it in memory, since nothing it holds outlives the test. The database,
        // SQLite, keeps a write-ahead log, so that a read goes on while Grafana writes: in
        // SQLite's default mode, a request whose read meets the lock of a write can answer 500,
        // `database is locked`, and the import's requests don't ask again.
        self.shell_ok(&format!(
            "set -e
            mkdir -p {DEPLOYMENT}/certs
            cp /root/grafana/ca.crt {DEPLOYMENT}/certs/managed-grafana-ca.crt
            docker run --detach --quiet --name grafana --publish 3443:3000 --volume /root/grafana:/grafana:ro \
                --volume /root/grafana/datasources:/etc/grafana/provisioning/datasources:ro \
                --tmpfs /var/lib/grafana:uid=472,gid=0,mode=0775 --env GF_DATABASE_WAL=true \
                --env GF_SERVER_PROTOCOL=https --env GF_SERVER_CERT_FILE=/grafana/server.crt \
                --env GF_SERVER_CERT_KEY=/grafana/server.key {image} > /dev/null"
        ));
        self.managed_grafana_until_ready();
        let account = self.managed_grafana(
            "POST",
            "/api/serviceaccounts",
            r#"{"name": "import", "role": "Admin"}"#,
        );
        let account: serde_json::Value = serde_json::from_str(&account).expect("the account");
        let token = self.managed_grafana(
            "POST",
            &format!("/api/serviceaccounts/{}/tokens", account["id"]),
            r#"{"name": "import"}"#,
        );
        let token: serde_json::Value = serde_json::from_str(&token).expect("the token");
        self.write(
            &format!("{DEPLOYMENT}/secrets/managed_grafana_token"),
            token["key"].as_str().expect("the token's key"),
        );
        vec![(
            "MANAGED_GRAFANA_URL".to_owned(),
            format!("https://{address}:3443"),
        )]
    }

    /// Waits until the stand-in managed Grafana answers its health check, asking every two
    /// seconds under a timeout of four minutes, which curl's `--retry-max-time` sets.
    fn managed_grafana_until_ready(&self) {
        let curl = curl_image();
        let address = self
            .container
            .inspect("{{range .NetworkSettings.Networks}}{{.IPAddress}}{{end}}");
        self.shell_ok(&format!(
            "docker run --rm --quiet --volume /root/grafana/ca.crt:/ca.crt:ro {curl} --silent \
                --show-error --fail --retry 1000 --retry-max-time 240 --max-time 10 --retry-all-errors \
                --retry-delay 2 --cacert /ca.crt \
                --output /dev/null https://{address}:3443/api/health"
        ));
    }

    /// Sends `method` for `path` to the stand-in managed Grafana as its administrator, with the
    /// JSON `body` unless it is empty, once Grafana answers, asking every two seconds under a
    /// timeout of a minute, and returns the body of its last answer. Panics if Grafana refuses,
    /// with that body. curl writes the body to a file, which it empties before it asks again: on
    /// its standard output, the body of an answer that it asks again after would precede the next
    /// one's.
    pub fn managed_grafana(&self, method: &str, path: &str, body: &str) -> String {
        let curl = curl_image();
        let address = self
            .container
            .inspect("{{range .NetworkSettings.Networks}}{{.IPAddress}}{{end}}");
        self.write("/root/grafana/request.json", body);
        let data = if body.is_empty() {
            ""
        } else {
            "--data-binary @/request.json"
        };
        // curl's image runs it as a user of its own, which writes into the directory.
        self.shell_ok(&format!(
            "mkdir -p -m 0777 /root/grafana/answer && rm -f /root/grafana/answer/body
            docker run --rm --quiet --volume /root/grafana/ca.crt:/ca.crt:ro \
                --volume /root/grafana/request.json:/request.json:ro \
                --volume /root/grafana/answer:/answer {curl} --silent --show-error \
                --fail-with-body --retry 1000 --retry-max-time 60 --max-time 10 --retry-all-errors \
                --retry-delay 2 --cacert /ca.crt --output /answer/body \
                --user admin:admin --header 'Content-Type: application/json' --request {method} {data} \
                https://{address}:3443{path}
            answered=$?
            cat /root/grafana/answer/body 2> /dev/null
            exit $answered"
        ))
    }

    /// Starts a front for the stand-in managed Grafana, on port 3445 of the server, with the
    /// Grafana's certificate, which hands each request to the Grafana until
    /// `managed_grafana_loads`. Returns the deployment's setting for it.
    pub fn front_managed_grafana(&self) -> Vec<(String, String)> {
        let caddy = include_str!("../../../../deploy/compose.yaml")
            .lines()
            .find_map(|line| line.trim().strip_prefix("image: caddy:"))
            .map(|image| format!("caddy:{image}"))
            .expect("the deployment's Caddy image");
        let address = self
            .container
            .inspect("{{range .NetworkSettings.Networks}}{{.IPAddress}}{{end}}");
        // A client that reaches an address sends no server name, which Caddy picks the
        // certificate by.
        let site = |answer: &str| {
            format!(
                "{{\n\tdefault_sni {address}\n}}\n\
                 :3445 {{\n\ttls /grafana/server.crt /grafana/server.key\n\tlog\n\t{answer}\n}}\n"
            )
        };
        self.write(
            "/root/front/ready.caddy",
            &site(&format!(
                "reverse_proxy https://{address}:3443 {{\n\t\ttransport http {{\n\t\t\ttls_insecure_skip_verify\n\t\t}}\n\t}}"
            )),
        );
        self.write(
            "/root/front/loading.caddy",
            &site(
                r#"respond `{"code":"Loading","message":"Your instance is loading, and will be ready shortly."}` 503"#,
            ),
        );
        self.write(
            "/root/front/ready-after-503.sh",
            "before=$(docker logs grafana-front 2>&1 | grep -c '\"status\":503')\n\
             until [ \"$(docker logs grafana-front 2>&1 | grep -c '\"status\":503')\" -gt \"$((before + 1))\" ]; do sleep 1; done\n\
             docker exec grafana-front caddy reload --config /front/ready.caddy --adapter caddyfile\n\
             echo answered 503 >> /root/front/loaded\n",
        );
        self.shell_ok(&format!(
            "docker run --detach --quiet --name grafana-front --publish 3445:3445 \
                --volume /root/grafana:/grafana:ro --volume /root/front:/front:ro {caddy} \
                caddy run --config /front/ready.caddy --adapter caddyfile > /dev/null"
        ));
        vec![(
            "MANAGED_GRAFANA_URL".to_owned(),
            format!("https://{address}:3445"),
        )]
    }

    /// Makes the front of the stand-in managed Grafana answer as a Grafana Cloud instance that
    /// slept does while it loads again, with a 503, until the client asks again after one, so
    /// that it answers 503 twice, then hand each request to the Grafana again. Returns at once; /root/front/loaded holds a
    /// line for each time the front answered 503 and then loaded.
    pub fn managed_grafana_loads(&self) {
        self.shell_ok(
            "docker exec grafana-front caddy reload --config /front/loading.caddy \
                --adapter caddyfile 2> /dev/null \
             && (timeout 600 sh /root/front/ready-after-503.sh > /dev/null 2>&1 &)",
        );
    }

    /// Makes an authority of the test's own named `authority`, as ca.crt in `directory` on the
    /// server, and a certificate it signed for the server's own address, as server.crt and
    /// server.key, each readable by every user, since the stand-ins run as users of their own.
    /// The deployment's containers reach the server's address, while no name on Compose's
    /// network resolves inside the server. Returns the address.
    fn issue_certificate(&self, directory: &str, authority: &str) -> String {
        let address = self
            .container
            .inspect("{{range .NetworkSettings.Networks}}{{.IPAddress}}{{end}}");
        self.shell_ok(&format!(
            "set -e
            mkdir -p {directory}
            cd {directory}
            openssl req -x509 -newkey rsa:2048 -nodes -keyout ca.key -out ca.crt -days 1 -subj /CN={authority} 2> /dev/null
            openssl req -newkey rsa:2048 -nodes -keyout server.key -out server.csr -subj /CN={address} 2> /dev/null
            echo subjectAltName=IP:{address} > san
            openssl x509 -req -in server.csr -CA ca.crt -CAkey ca.key -CAcreateserial -out server.crt -days 1 -extfile san 2> /dev/null
            chmod 644 ./*.crt ./*.key"
        ));
        address
    }

    /// Starts the stand-in for an alert integration on the server: a collector that receives
    /// Alertmanager's webhooks on the server's own address, port 9099, and writes each to
    /// /root/receiver/out/received.json. Returns the address to send them to.
    pub fn start_alert_receiver(&self) -> String {
        let image = compose(&[
            "--file",
            "../../deploy/observability/compose.yaml",
            "config",
            "--images",
            "collector",
        ]);
        let address = self
            .container
            .inspect("{{range .NetworkSettings.Networks}}{{.IPAddress}}{{end}}");
        self.write(
            "/root/receiver/config.yaml",
            "receivers:\n  webhook_event:\n    endpoint: 0.0.0.0:9099\n    path: /alerts\n\
             exporters:\n  file:\n    path: /receiver/out/received.json\n\
             service:\n  pipelines:\n    logs:\n      receivers: [webhook_event]\n      exporters: [file]\n",
        );
        self.shell_ok(&format!(
            "set -e
            mkdir -p /root/receiver/out && chmod 777 /root/receiver/out
            docker run --detach --quiet --name receiver --publish 9099:9099 --volume /root/receiver:/receiver {image} \
                --config=/receiver/config.yaml > /dev/null"
        ));
        format!("http://{address}:9099/alerts")
    }

    /// Starts the stand-in for a mail server on the server: Mailpit, from compose.yaml, whose SMTP
    /// server takes email on the server's own address, port 1025, with no TLS and no
    /// credentials, and whose API answers inside the server on port 8025. Returns the settings
    /// that send the API's email to it.
    pub fn start_mail_server(&self) -> Vec<(String, String)> {
        let image = compose(&["config", "--images", "mailpit"]);
        let address = self
            .container
            .inspect("{{range .NetworkSettings.Networks}}{{.IPAddress}}{{end}}");
        self.shell_ok(&format!(
            "set -e
            docker run --detach --quiet --name mailpit --publish 1025:1025 --publish 127.0.0.1:8025:8025 {image} > /dev/null
            timeout 60 sh -c 'until wget -q -O /dev/null http://127.0.0.1:8025/readyz 2> /dev/null; do sleep 1; done'"
        ));
        [
            ("EMAIL", "smtp"),
            ("SMTP_HOST", address.as_str()),
            ("SMTP_PORT", "1025"),
            ("SMTP_SECURITY", "none"),
            ("EMAIL_FROM", "AntWorker <noreply@example.com>"),
        ]
        .iter()
        .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
        .collect()
    }

    /// Starts the stand-in for the provider of the deployment's buckets on the server, once:
    /// SeaweedFS, serving S3 over HTTPS on the server's own address, with a certificate for that
    /// address from an authority of the test's own, which the deployment trusts as
    /// certs/backup-ca.crt, and with the bucket `backups` for the bundled database's backups.
    /// Each bucket keeps what is deleted in it for 7 days, as the deployment asks of a provider's
    /// (OPS-22): its versioning is on, a lifecycle rule expires its noncurrent versions after 7
    /// days, and the server's key pair, `e2e`, acts under a policy that lets it neither delete a
    /// version nor write the bucket's versioning or lifecycle, which only the operator's key
    /// pair, `operator`, may. Writes the buckets' secrets, and returns the address the buckets
    /// answer at.
    // part: files
    /// It also holds `files`, for files' bytes, whose certificate the deployment trusts as
    /// certs/files-ca.crt.
    // end part: files
    fn start_buckets(&self) -> String {
        if let Some(address) = self.buckets.get() {
            return address.clone();
        }
        let image = compose(&["config", "--images", "bucket"]);
        let address = self.issue_certificate("/root/bucket", "e2e-bucket-authority");
        self.write(
            "/root/bucket/s3.json",
            r#"{"identities":[{"name":"operator","credentials":[{"accessKey":"operator","secretKey":"operator-secret"}],"actions":["Admin","Read","Write","List","Tagging"]}]}"#,
        );
        self.write("/root/bucket/policy.json", &server_key_policy());
        self.shell_ok(&format!(
            "set -e
            cd /root/bucket
            chmod 644 ./*
            mkdir -p {DEPLOYMENT}/certs
            cp ca.crt {DEPLOYMENT}/certs/backup-ca.crt
            # SeaweedFS grows 7 volumes for each collection at its first write, its own default
            # one included, which it writes to about a minute after it starts, while each
            # bucket's objects take a collection of their own: a deployment's first backup after
            # that would find room for one volume of the 8 it allows by default, and fail.
            docker run --detach --quiet --name bucket --publish 8334:8334 --volume /root/bucket:/bucket:ro {image} \
                server -dir=/data -volume.max=100 -s3 -s3.port=8333 -s3.port.https=8334 \
                -s3.cert.file=/bucket/server.crt -s3.key.file=/bucket/server.key -s3.config=/bucket/s3.json > /dev/null"
        ));
        self.create_bucket("backups");
        // The server's key pair, under its policy. SeaweedFS's shell prints the new user, then
        // the policy that it attached.
        self.shell_ok(
            "set -e
            shell() { echo \"$1\" | docker exec --interactive bucket weed shell -master=localhost:9333 -filer=localhost:8888 2>&1; }
            shell 's3.user.create -name server -access_key e2e -secret_key e2e-secret' | grep -q '\"name\":\"server\"'
            shell 's3.policy -put -name=server -file=/bucket/policy.json' > /dev/null
            shell 's3.policy.attach -policy server -user server' | grep -q '\"policy\":\"server\"'",
        );
        self.keep_deleted("backups");
        let secrets = vec![
            ("backup_s3_key", "e2e"),
            ("backup_s3_key_secret", "e2e-secret"),
            // The API's key ring, which `just server-setup` generates: one key, 32 bytes of 7.
            (
                "encryption_keys",
                "1:BwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwc=",
            ),
        ];
        // part: files
        self.shell_ok(&format!(
            "cp /root/bucket/ca.crt {DEPLOYMENT}/certs/files-ca.crt"
        ));
        self.create_bucket("files");
        self.keep_deleted("files");
        // A deployment whose replicas reach the files bucket runs the scanner too, which
        // `Deployment::on_a_new_server` seeds on a server that reaches another's bucket.
        self.seed_signatures();
        let secrets = [
            secrets,
            vec![
                ("files_s3_key", "e2e"),
                ("files_s3_key_secret", "e2e-secret"),
            ],
        ]
        .concat();
        // end part: files
        for (secret, value) in secrets {
            self.write(&format!("{DEPLOYMENT}/secrets/{secret}"), value);
        }
        self.buckets.get_or_init(|| address).clone()
    }

    /// Creates the bucket `name` in the buckets' stand-in, without versioning. SeaweedFS takes a
    /// few seconds to start, and its shell can't create a bucket before it answers. Named the
    /// filer, the shell reaches it at once, rather than waiting for the master to list it.
    pub fn create_bucket(&self, name: &str) {
        self.shell_ok(&format!(
            "timeout 120 sh -c \"until echo s3.bucket.create -name {name} | docker exec --interactive bucket weed shell -master=localhost:9333 -filer=localhost:8888 2> /dev/null | grep -q created; do sleep 1; done\""
        ));
    }

    /// Has the stand-in's bucket `name` keep what is deleted in it for 7 days: turns its
    /// versioning on, and gives it a lifecycle rule that expires its noncurrent versions after 7
    /// days, with the operator's key pair.
    fn keep_deleted(&self, name: &str) {
        self.configure_bucket(
            name,
            "versioning",
            "<VersioningConfiguration><Status>Enabled</Status></VersioningConfiguration>",
        );
        self.configure_bucket(
            name,
            "lifecycle",
            "<LifecycleConfiguration><Rule><ID>keep-deleted</ID><Filter><Prefix></Prefix></Filter>\
             <Status>Enabled</Status><NoncurrentVersionExpiration><NoncurrentDays>7</NoncurrentDays>\
             </NoncurrentVersionExpiration></Rule></LifecycleConfiguration>",
        );
    }

    /// Sends the stand-in's bucket `bucket` the configuration `body` of its `query`, such as
    /// `versioning`, as S3's PUT of a bucket's configuration does, with the operator's key pair.
    pub fn configure_bucket(&self, bucket: &str, query: &str, body: &str) {
        self.shell_ok(&format!(
            "docker exec bucket curl --silent --show-error --fail --aws-sigv4 aws:amz:us-east-1:s3 \
             --user operator:operator-secret -X PUT --data '{body}' 'http://localhost:8333/{bucket}?{query}'"
        ));
    }

    /// Starts the buckets' stand-in, as `start_buckets` does, and writes the bundled database's
    /// secrets beside its bucket's, then returns the settings of its backup bucket, and the
    /// hour of its daily backup: the one twelve hours after the server's clock now. At that
    /// hour the deployment's backup service takes a backup that no test asked for, which a test
    /// that lists the bucket's backups while it runs across that hour finds among them (TEST-06).
    pub fn start_bucket(&self) -> Vec<(String, String)> {
        let address = self.start_buckets();
        let hour = self.shell_ok("echo $(( ($(date -u +%s) / 3600 + 12) % 24 ))");
        self.write(
            &format!("{DEPLOYMENT}/secrets/backup_cipher_pass"),
            "the passphrase of the e2e tests' backups",
        );
        // The bundled database's superuser password, which the setup writes with the bucket's.
        self.write(
            &format!("{DEPLOYMENT}/secrets/postgres_password"),
            "the superuser's password of the e2e tests' database",
        );
        [
            ("BACKUP_S3_ENDPOINT", address.as_str()),
            ("BACKUP_S3_PORT", "8334"),
            ("BACKUP_S3_REGION", "us-east-1"),
            ("BACKUP_S3_BUCKET", "backups"),
            ("BACKUP_S3_URI_STYLE", "path"),
            ("BACKUP_HOUR", hour.as_str()),
        ]
        .iter()
        .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
        .collect()
    }

    // part: files
    /// Starts the buckets' stand-in, as `start_buckets` does, and returns the settings of its
    /// files bucket, which every deployment's replicas reach (the files spec's "Storage").
    pub fn start_files_bucket(&self) -> Vec<(String, String)> {
        let address = self.start_buckets();
        [
            ("FILES_S3_ENDPOINT", address.as_str()),
            ("FILES_S3_PORT", "8334"),
            ("FILES_S3_REGION", "us-east-1"),
            ("FILES_S3_BUCKET", "files"),
            ("FILES_S3_URI_STYLE", "path"),
        ]
        .iter()
        .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
        .collect()
    }
    // end part: files
}

#[test]
fn test_06_the_server_s_shell_panics_on_a_command_whose_first_word_is_sleep() {
    let refusal = |command: &'static str| std::panic::catch_unwind(|| refuse_a_sleep(command));

    let sleeps = [
        refusal("sleep 5"),
        refusal("sleep"),
        refusal("\n  sleep 5 && docker ps"),
    ];
    let looped = refusal("timeout 30 sh -c 'until [ -e /root/ready ]; do sleep 1; done'");

    for slept in &sleeps {
        assert!(slept.is_err());
    }
    assert!(looped.is_ok());
}
