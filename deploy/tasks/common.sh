# The helpers of every task of deploy.sh: its messages, the settings, Compose, the lock, and
# installing and putting back the release's files. deploy.sh sources it, so it shares the
# script's variables, as each file of tasks/ does.

say() { printf '%s\n' "deploy: $*"; }
fail() {
    printf '%s\n' "deploy: $*" >&2
    exit 1
}

# The value of the setting $1 in settings.env, or $2 when it is unset or empty.
setting() {
    value=$(sed -n "s/^$1=//p" "$deployment/settings.env" | tail -n 1)
    printf '%s' "${value:-${2:-}}"
}

# Fails unless $2, the value of the setting $1, is a whole number from $3 to $4, written in digits
# without a leading zero: the shell's arithmetic reads 010 as 8, and `[` takes a number beyond the
# shell's range for no number, which `if` reads as false.
whole_number() {
    case $2 in
        '' | *[!0-9]* | 0?*) fail "$1 is a whole number from $3 to $4, in digits without a leading zero, not '$2'" ;;
    esac
    if [ "${#2}" -gt "${#4}" ] || [ "$2" -lt "$3" ] || [ "$2" -gt "$4" ]; then fail "$1 is a whole number from $3 to $4, not $2"; fi
}

# Fails unless $2, the value of the setting $1, is an IPv4 range in CIDR notation as Docker writes
# one, so that the two compare as text: four numbers from 0 to 255, none with a leading zero, a
# prefix of $3 to $4 bits, and no bit set beyond the prefix.
ipv4_range() {
    octet='(25[0-5]|2[0-4][0-9]|1[0-9][0-9]|[1-9]?[0-9])'
    if ! printf '%s\n' "$2" | grep -Eqx "($octet\.){3}$octet/[1-9][0-9]?"; then
        fail "$1 is an IPv4 range in CIDR notation, such as 172.16.221.0/24, not '$2'"
    fi
    bits=${2##*/}
    if [ "$bits" -lt "$3" ] || [ "$bits" -gt "$4" ]; then fail "$1 has a prefix of $3 to $4 bits, not $bits"; fi
    IFS=. read -r first second third fourth << EOF
${2%/*}
EOF
    address=$(((first << 24) + (second << 16) + (third << 8) + fourth))
    if [ $((address & ((1 << (32 - bits)) - 1))) -ne 0 ]; then
        fail "$1 names a range by its first address, such as 172.16.221.0/24, and '$2' sets a bit beyond its prefix"
    fi
}

compose() {
    # shellcheck disable=SC2086 # $profiles holds one --profile option per word.
    docker compose --project-name "$project" --project-directory "$deployment" \
        --file "$deployment/compose.yaml" --env-file "$deployment/settings.env" \
        --env-file "$state/deploy.env" $profiles "$@"
}

# The ID of the deployment's container of the service $1, running or not, if it has one. A
# container that `compose run` starts from the service is a one-off, which this never names: one
# may run at any moment, as restore-inputs runs one without the lock.
service_container() {
    docker ps --all --quiet --filter "label=com.docker.compose.project=$project" \
        --filter "label=com.docker.compose.service=$1" --filter label=com.docker.compose.oneoff=False | head -n 1
}

# The ID of the running container of the deployment's service $1, if one runs: never a one-off,
# as for service_container.
running() {
    docker ps --quiet --filter "label=com.docker.compose.project=$project" \
        --filter "label=com.docker.compose.service=$1" --filter label=com.docker.compose.oneoff=False \
        --filter status=running | head -n 1
}

# One deploy, backup or restore at a time (OPS-14). A task takes the lock state/lock, and refuses
# while another task holds it, then holds state/running, which `status` looks at: status takes that
# one for an instant, which delays a task rather than refusing it. The kernel releases both once the
# last of the task's processes ends, however it ends, so no lock outlives its task.
lock() {
    mkdir -p "$state"
    exec 9>> "$state/lock" 8>> "$state/running"
    if ! flock -n 9; then fail "another deploy, backup or restore is running"; fi
    flock 8
    if [ -d "$state/previous" ]; then
        say "an earlier deploy stopped before its replicas served, and didn't put back the deployment files it replaced; putting them back"
        put_back
    fi
    trap finish EXIT
    trap 'exit 1' HUP INT TERM
}

# Runs as the script exits, once it holds the lock: a deploy that stops before its replicas serve
# puts back the deployment files it replaced, which it kept in state/previous/.
finish() {
    status=$?
    if [ "$status" -ne 0 ] && [ -d "$state/previous" ]; then
        say "putting back the deployment files that this deploy replaced"
        put_back
    fi
}

# Puts back the deployment files in state/previous/, which a deploy replaced and whose replicas
# never served. If that fails, they stay there, for the next task to put back (ADR-0050).
put_back() {
    # In a subshell, which stops at the first command that fails, as the script does. Under a
    # condition, such as `if`, it wouldn't: the shell ignores -e there.
    set +e
    (
        set -e
        copy_release "$state/previous" "$deployment"
    )
    copied=$?
    set -e
    if [ "$copied" -ne 0 ]; then
        fail "couldn't put back the deployment files, so $deployment holds some of them and some of the release that replaced them. They stay in $state/previous, and the next deploy, backup or restore puts them back, once the error above is solved"
    fi
    rm -rf "$state/previous"
}

# Makes the directory $2 hold exactly the files of the directory $1, writing each file in place,
# so a container that mounts the directory or the file sees the new contents. Without $1, $2 goes.
sync_directory() {
    if [ ! -d "$1" ]; then
        rm -rf "$2"
        return
    fi
    mkdir -p "$2"
    (cd "$1" && find . -type d) | while IFS= read -r directory; do mkdir -p "$2/$directory"; done
    (cd "$1" && find . -type f) | while IFS= read -r file; do cp "$1/$file" "$2/$file"; done
    (cd "$2" && find . -type f) | while IFS= read -r file; do
        if [ ! -e "$1/$file" ]; then rm "$2/$file"; fi
    done
}

# A fingerprint of the files under the directory $1: the same files give the same one.
fingerprint() {
    if [ -d "$1" ]; then (cd "$1" && find . -type f -exec cksum {} + | sort | cksum); fi
}

# Makes the deployment files in the directory $2 those of the directory $1. A file or a directory
# that $1 lacks goes from $2, such as one that a later release adds and a deploy of it that fails
# takes away again (ADR-0050).
copy_release() {
    # Each file is renamed into place, so a deploy.sh that runs, whose shell reads it as it goes,
    # goes on reading the one it started with.
    for file in compose.yaml deploy.sh verify-release.sh import-grafana.sh settings.env.example; do
        if [ -f "$1/$file" ]; then
            cp "$1/$file" "$2/$file.next"
            mv "$2/$file.next" "$2/$file"
        else
            rm -f "$2/$file"
        fi
    done
    # tasks/ holds the files that deploy.sh sources as it starts, each renamed into place too.
    if [ -d "$1/tasks" ]; then
        mkdir -p "$2/tasks"
        for file in "$2"/tasks/*; do
            if [ -f "$file" ] && [ ! -f "$1/tasks/${file##*/}" ]; then rm -f "$file"; fi
        done
        for file in "$1"/tasks/*; do
            if [ -f "$file" ]; then
                cp "$file" "$2/tasks/${file##*/}.next"
                mv "$2/tasks/${file##*/}.next" "$2/tasks/${file##*/}"
            fi
        done
    else
        rm -rf "$2/tasks"
    fi
    directories="caddy observability tools"
    # part: files
    directories="$directories scanner"
    # end part: files
    for directory in $directories; do
        sync_directory "$1/$directory" "$2/$directory"
    done
}

# Installs this release's files into the deployment's directory, and keeps the ones they replace
# in state/previous/ until the release's replicas serve. Those are copied into
# state/previous.next/, which takes the name once it holds them all, since putting back only some
# of them would remove the others.
install_release() {
    if [ "$here" = "$deployment" ]; then return; fi
    if [ -f "$deployment/compose.yaml" ]; then
        rm -rf "$state/previous.next"
        mkdir -p "$state/previous.next"
        copy_release "$deployment" "$state/previous.next"
        mv "$state/previous.next" "$state/previous"
    fi
    copy_release "$here" "$deployment"
}

# The services of the observability stack that read their configuration files only when they
# start.
stack_services="collector collector-managed prometheus alertmanager loki tempo grafana"

# The directory of the files that the service $1 of the stack reads when it starts. The managed
# backend's collector reads the collector's. Grafana reads its dashboards every 30 seconds on its
# own, and its provisioning only when it starts.
configuration_of() {
    case $1 in
        collector-managed) printf '%s\n' "$deployment/observability/collector" ;;
        grafana) printf '%s\n' "$deployment/observability/grafana/provisioning" ;;
        *) printf '%s\n' "$deployment/observability/$1" ;;
    esac
}

# The running services of the stack whose files changed since they read them, one per line. For
# each service it leaves running, a deploy records the fingerprint of the files the service read,
# in state/read/, so the files of a deploy that stopped before its services read them still
# count as changed at the next deploy. A service that a deploy starts reads the files as it
# starts, so the deploy finds these before it starts any.
stale_services() {
    for service in $stack_services; do
        if [ -z "$(running "$service")" ]; then continue; fi
        if [ "$(cat "$state/read/$service" 2> /dev/null)" != "$(fingerprint "$(configuration_of "$service")")" ]; then
            printf '%s\n' "$service"
        fi
    done
}

# Records the fingerprint of the files that each running service of the stack has read.
record_configuration() {
    mkdir -p "$state/read"
    for service in $stack_services; do
        if [ -n "$(running "$service")" ]; then
            fingerprint "$(configuration_of "$service")" > "$state/read/$service"
        else
            rm -f "$state/read/$service"
        fi
    done
}

# Makes each service in $1, which runs with configuration files that changed since it read them,
# read them again: Prometheus and Alertmanager reload on SIGHUP, and the others restart. The
# deploy reloads Caddy itself.
reread_configuration() {
    for service in $1; do
        say "$service's configuration changed; it reads it again"
        case $service in
            prometheus | alertmanager) compose kill --signal SIGHUP "$service" ;;
            *) compose restart "$service" ;;
        esac
    done
}

# Fails unless each line of settings.env is of the forms that docs/operations/deploy.md's "The
# settings file" lists, naming the first line of another form by its number and the setting it
# sets, and nothing of its value, and then when the environment holds a variable of a name that
# a line of the file sets, or that follows a `${` in the release's compose.yaml, naming the first
# such variable that `env` prints. `form` is what a line may be, and `refused` the value of a line
# of that form that may not be: one that starts with a quote, that starts or ends with a space
# or with one of `spaces`, the bytes of the characters beyond ASCII that Unicode lists as white
# space (U+0085, U+00A0, U+1680, U+2000 to U+200A, U+2028, U+2029, U+202F, U+205F and U+3000),
# or that holds one of [:cntrl:], ASCII's control characters in the C locale, $, \, or # after
# a space.
settings_lines() {
    if [ ! -f "$deployment/settings.env" ]; then
        fail "$deployment/settings.env is missing; copy settings.env.example there and set its values"
    fi
    form='^(|#.*|[A-Z][A-Z0-9_]*=.*)$'
    spaces=$(printf '\302\205|\302\240|\341\232\200|\342\200[\200\201\202\203\204\205\206\207\210\211\212\250\251\257]|\342\201\237|\343\200\200')
    refused="^[A-Z][A-Z0-9_]*=([ \"']|($spaces)|.*( \$|($spaces)\$|[[:cntrl:]\\\\\$]| #))"
    number=$({
        LC_ALL=C grep -anvE "$form" "$deployment/settings.env" || true
        LC_ALL=C grep -anE "$refused" "$deployment/settings.env" || true
    } | cut -d: -f1 | sort -n | head -n 1)
    if [ -n "$number" ]; then
        name=$(LC_ALL=C sed -n "${number}s/^\([A-Z][A-Z0-9_]*\)=.*/\1/p" "$deployment/settings.env")
        fail "line $number of settings.env${name:+, which sets $name,} is none of the forms that a deploy reads: an empty line, a comment that starts with #, or NAME=value, with a NAME of capital letters, digits and underscores that starts with a letter, and a value that, unless empty, starts and ends with no space, of ASCII's or of Unicode's, starts with no quote, and holds no tab or other control character of ASCII's, no \$ or \\, and no # after a space (docs/operations/deploy.md#the-settings-file)"
    fi
    # Compose takes a variable of the environment that it runs in over settings.env's line of
    # that name, and where no line sets it, so the services would get a value that no check of
    # this script read. The names are those that settings.env's lines set, and each that follows
    # a `${` in the release's compose.yaml.
    set_names=$({
        LC_ALL=C sed -n 's/^\([A-Z][A-Z0-9_]*\)=.*/\1/p' "$deployment/settings.env"
        # shellcheck disable=SC2016 # The pattern matches a `${` of the file's text.
        LC_ALL=C grep -o '\${[A-Z][A-Z0-9_]*' "$here/compose.yaml" | cut -c 3-
    })
    if [ -n "$set_names" ]; then
        shadowed=$(env | LC_ALL=C sed -n 's/^\([A-Z][A-Z0-9_]*\)=.*/\1/p' | LC_ALL=C grep -Fx -e "$set_names" | head -n 1)
        if [ -n "$shadowed" ]; then
            fail "the environment that this task runs in sets $shadowed, which Compose would read there, whatever settings.env holds; run the task without it (docs/operations/deploy.md#the-settings-file)"
        fi
    fi
}

# Reads and checks the settings this script acts on.
read_settings() {
    settings_lines
    database=$(setting DATABASE bundled)
    telemetry=$(setting TELEMETRY self-hosted)
    replicas=$(setting API_REPLICAS 2)
    pool=$(setting DATABASE_MAX_CONNECTIONS 10)
    connections=$(setting POSTGRES_MAX_CONNECTIONS 100)
    whole_number API_REPLICAS "$replicas" 1 20
    whole_number DATABASE_MAX_CONNECTIONS "$pool" 1 1000
    whole_number POSTGRES_MAX_CONNECTIONS "$connections" 20 10000
    if [ -z "$(setting API_ADDRESS)" ]; then fail "API_ADDRESS is required"; fi
    # The subnet of the network that only Caddy and the replicas join, which the replicas trust
    # (SEC-13): 64 addresses hold Caddy and both colors of 20 replicas.
    proxy_subnet=$(setting PROXY_SUBNET 172.16.221.0/24)
    ipv4_range PROXY_SUBNET "$proxy_subnet" 16 26
    case $(setting EMAIL) in
        smtp | off) ;;
        *) fail "EMAIL is smtp or off, not '$(setting EMAIL)' (docs/operations/deploy.md#email)" ;;
    esac
    # Email goes unencrypted only to a mail server on this server itself, at one of its own
    # addresses, since every connection that the deployment opens beyond the server uses TLS
    # (OPS-17): an email holds the code that proves an address, or resets a password.
    if [ "$(setting EMAIL)" = smtp ] && [ "$(setting SMTP_SECURITY starttls)" = none ] \
        && ! ip -o addr 2> /dev/null | awk '{ print $4 }' | cut -d/ -f1 | grep -qxF -- "$(setting SMTP_HOST)"; then
        fail "SMTP_SECURITY=none sends email unencrypted, which only a mail server at one of this server's own addresses may take, and SMTP_HOST is none of them: set SMTP_SECURITY to starttls or tls (docs/operations/deploy.md#email)"
    fi
    # part: files
    for name in FILES_S3_ENDPOINT FILES_S3_REGION FILES_S3_BUCKET; do
        if [ -z "$(setting "$name")" ]; then fail "$name is required, for the bucket of files' bytes (docs/operations/deploy.md#the-files-bucket)"; fi
    done
    whole_number FILES_S3_PORT "$(setting FILES_S3_PORT 443)" 1 65535
    case $(setting FILES_S3_URI_STYLE host) in
        host | path) ;;
        *) fail "FILES_S3_URI_STYLE is host or path, not '$(setting FILES_S3_URI_STYLE)'" ;;
    esac
    whole_number FILE_MAX_BYTES "$(setting FILE_MAX_BYTES 10485760)" 1 20971520
    if [ -n "$(setting FILE_DELETION_DELAY_DAYS)" ]; then
        whole_number FILE_DELETION_DELAY_DAYS "$(setting FILE_DELETION_DELAY_DAYS)" 1 3657
    fi
    # end part: files
    whole_number BUCKETS_KEEP_DELETED_DAYS "$(setting BUCKETS_KEEP_DELETED_DAYS 7)" 0 365
    profiles=""
    case $database in
        bundled)
            profiles="$profiles --profile database"
            for name in BACKUP_S3_ENDPOINT BACKUP_S3_REGION BACKUP_S3_BUCKET; do
                if [ -z "$(setting "$name")" ]; then fail "$name is required with DATABASE=bundled, for its backups (docs/operations/backups.md)"; fi
            done
            whole_number BACKUP_S3_PORT "$(setting BACKUP_S3_PORT 443)" 1 65535
            case $(setting BACKUP_S3_URI_STYLE host) in
                host | path) ;;
                *) fail "BACKUP_S3_URI_STYLE is host or path, not '$(setting BACKUP_S3_URI_STYLE)'" ;;
            esac
            whole_number BACKUP_RETENTION_DAYS "$(setting BACKUP_RETENTION_DAYS 28)" 1 3650
            whole_number BACKUP_HOUR "$(setting BACKUP_HOUR 3)" 0 23
            ;;
        managed) ;;
        *) fail "DATABASE is bundled or managed, not '$database'" ;;
    esac
    case $telemetry in
        self-hosted)
            profiles="$profiles --profile telemetry --profile observability"
            if [ -z "$(setting GRAFANA_ADDRESS)" ]; then fail "GRAFANA_ADDRESS is required with TELEMETRY=self-hosted"; fi
            # The name of Grafana's administrator, which is the operator's own choice, and never
            # the one that every Grafana starts with (SEC-14).
            administrator=$(setting GRAFANA_ADMIN_USER)
            case $administrator in
                '') fail "GRAFANA_ADMIN_USER is required with TELEMETRY=self-hosted: the name that Grafana's administrator signs in with (docs/operations/deploy.md#grafana)" ;;
                *[!A-Za-z0-9._@-]*) fail "GRAFANA_ADMIN_USER is 1 to 64 letters, digits, dots, underscores, hyphens and at signs" ;;
                [Aa][Dd][Mm][Ii][Nn]) fail "GRAFANA_ADMIN_USER is the name that every Grafana starts with: choose another (docs/operations/deploy.md#grafana)" ;;
            esac
            if [ "${#administrator}" -gt 64 ]; then fail "GRAFANA_ADMIN_USER is 1 to 64 letters, digits, dots, underscores, hyphens and at signs"; fi
            ;;
        managed)
            profiles="$profiles --profile managed-telemetry"
            case $(setting MANAGED_OTLP_ENDPOINT) in
                https://?*) ;;
                *) fail "MANAGED_OTLP_ENDPOINT is the managed backend's https URL, with TELEMETRY=managed (OPS-17)" ;;
            esac
            if [ -z "$(setting MANAGED_OTLP_USER)" ]; then fail "MANAGED_OTLP_USER is required with TELEMETRY=managed"; fi
            case $(setting MANAGED_GRAFANA_URL) in
                '' | https://?*) ;;
                *) fail "MANAGED_GRAFANA_URL is the managed Grafana's https URL, or empty (OPS-17)" ;;
            esac
            ;;
        off) ;;
        *) fail "TELEMETRY is self-hosted, managed or off, not '$telemetry'" ;;
    esac
}

# Fails unless the connections of both colors' replicas, of migrate and of an operator's subcommand
# fit within what Postgres allows the roles that aren't superusers, as docs/operations/deploy.md's
# Scaling says (OPS-18).
check_connections() {
    needed=$((2 * replicas * (pool + 1) + 2))
    allowed=$((connections - 3))
    if [ "$needed" -gt "$allowed" ]; then
        fail "a deploy runs 2 colors of $replicas replicas, each opening up to $((pool + 1)) connections, migrate 1, and an operator's subcommand 1 beside them, which is $needed; Postgres allows $allowed (POSTGRES_MAX_CONNECTIONS less 3). Lower API_REPLICAS or DATABASE_MAX_CONNECTIONS, or raise POSTGRES_MAX_CONNECTIONS"
    fi
}

random() { od -An -N24 -tx1 /dev/urandom | tr -d ' \n'; }
