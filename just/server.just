# The tasks on the reference deployment's server, each run from a developer's machine over SSH
# (OPS-19). The justfile imports this file.

# Deploys a release to the reference deployment on `host`, an SSH destination such as a Host of
# ~/.ssh/config, `production`, or deploy@203.0.113.7 (OPS-14): the latest release, or the one whose
# version follows the host, such as `just deploy production 1.4.0`. It refuses a version that no
# release has, copies the deployment's files from the release's tag to the server, and runs that
# release's deploy/deploy.sh there, which verifies the release's images before it pulls them, and
# removes the other releases' files and the images that nothing uses once its replicas serve.
# `--allow-restart` lets it restart a service that runs once, such as Postgres or Caddy, and
# replace the network of Caddy and the replicas when `PROXY_SUBNET` names another subnet than the
# network's, which stops Caddy and every replica until the release's replicas serve.
# docs/operations/deploy.md describes a deploy.
[doc("Deploys the latest release to a server, as `just deploy production`; `just deploy production 1.4.0` deploys 1.4.0")]
[group('server')]
deploy host *arguments:
    {{ xtask }} deploy {{ host }} {{ arguments }}

# Takes a full base backup of the bundled database of the reference deployment on `host` (OPS-15).
[doc("Takes a full backup of a server's bundled database")]
[group('server')]
backup host:
    {{ xtask }} backup {{ host }}

# Restores the bundled database of the reference deployment on `host`, as it stood at `moment`, a
# time with its offset from UTC as Postgres writes it, or at the latest moment its backups hold
# (OPS-15). `--allow-unarchived` lets it restore although the database's log doesn't reach the
# bucket, as `just restore production --allow-unarchived`. `--bucket-as-of` and a time restore
# from the backups as their bucket held them at that time, whatever it holds now, as after
# someone who holds the server deleted them (OPS-22): the moment, or `""` for the latest state
# that they hold, comes before it.
# docs/operations/backups.md describes a restore.
[doc("Restores a server's bundled database, as it stood at a moment")]
[group('server')]
restore host moment="" *options:
    {{ xtask }} restore {{ host }} {{ quote(moment) }} {{ options }}

# Sets up the server that SSH reaches at `host`, as root or a user that may run sudo without a
# password, for the reference deployment of the release `version`, or of the latest release
# (OPS-19): asks for the settings and the secrets that the settings' choices need, then installs
# Docker on Debian and Ubuntu, prepares the user the deployment runs as, logs it in to the
# registry, and writes what it asked. Run again, it changes them. docs/operations/deploy.md
# describes it.
[doc("Sets up a server for the deployment, asking for its settings")]
[group('server')]
server-setup host version="":
    {{ xtask }} server-setup {{ host }} {{ version }}

# Checks what a deploy of the release `version`, or of the latest release, to the reference
# deployment on `host` needs, and changes nothing of the deployment but an object that it writes
# to each bucket and deletes (OPS-19, OPS-22): on the server, the settings, the secrets, Docker,
# the release, the memory, the buckets and a managed backend; from here, where its addresses
# point and whether its ports 80 and 443 answer.
[doc("Checks what a deploy to a server needs")]
[group('server')]
server-check host version="":
    {{ xtask }} server-check {{ host }} {{ version }}

# Shows the state of the reference deployment on `host` (OPS-19): which color serves, each of its
# containers with its state and its image's version, when the backups last succeeded, the data
# that each restore moved aside, and the server's free disk and memory. It changes nothing.
# docs/operations/deploy.md describes it.
[doc("Shows what a server runs, its backups, and its free disk and memory")]
[group('server')]
status host:
    {{ xtask }} status {{ host }}

# Shows the last 100 lines of the logs of the reference deployment's `services` on `host`, `api`
# for both colors' replicas, or of every service without one (OPS-19). `--follow` goes on showing
# the lines that follow, until Ctrl-C.
[doc("Shows the last log lines of a server's services")]
[group('server')]
logs host *services:
    {{ xtask }} logs {{ host }} {{ services }}

# Writes a new key in place of `key`, one of the two that a deploy of the reference deployment on
# `host` generated (OPS-19): `hmac_key`, the key of the API's keyed hashes, or
# `grafana_secret_key`, the one under which Grafana encrypts what it stores. The next deploy
# gives the new key to the services that read it. docs/operations/deploy.md says what each
# replacement ends.
[doc("Writes a new key in place of one that a deploy generated on a server")]
[group('server')]
replace-key host key:
    {{ xtask }} replace-key {{ host }} {{ quote(key) }}

# Removes the authenticator app and the recovery codes of the account that holds `email` on the
# reference deployment on `host`, ends every session of the account, and tells the address, for a
# user who lost both, once you have checked, your own way, that the person who asks owns the
# account (AUTH-072, ADR-0135). It runs the API's subcommand `remove-second-factor` with the image of
# the color that serves, and exits 1, changing nothing, when no account holds the address or it has
# no app. docs/operations/deploy.md says when to run it.
[doc("Removes a lost authenticator app from an account on a server")]
[group('server')]
remove-second-factor host email:
    {{ xtask }} remove-second-factor {{ host }} {{ quote(email) }}

# Ends every session of the account that holds `whose`, an email address, on the reference
# deployment on `host`, or, with `--all` as `whose`, of every account: each signs in again
# (AUTH-094). It runs the API's subcommand `end-sessions` with the image of the color that serves,
# and exits 1, changing nothing, when no account holds the address, or no session is there to
# end. docs/operations/deploy.md says when to run it.
[doc("Ends the sessions of an account on a server, or of every account")]
[group('server')]
end-sessions host whose:
    {{ xtask }} end-sessions {{ host }} {{ quote(whose) }}

# Shows what deleting the account that holds `email` on the reference deployment on `host` would
# delete, changing nothing, or, with `--confirm` as `confirm`, deletes it, as its user's own
# deletion deletes it, with each workspace whose only member is its user, once you have checked,
# your own way, that the person who asks owns the address (ACCOUNTS-039, ADR-0271). It runs the
# API's subcommand `delete-account` with the image of the color that serves, and exits 1,
# changing nothing, when no account holds the address, when its user owns a workspace that has
# another member, showing the ID of each such workspace (ACCOUNTS-041), or, with `--confirm`,
# when another transaction, such as a request of the user's or a job, held what the deletion
# deletes, or a request of the user's added a membership while it ran. docs/operations/deploy.md
# says when to run it.
[doc("Shows what deleting an account on a server deletes, or deletes it")]
[group('server')]
delete-account host email confirm="":
    {{ xtask }} delete-account {{ host }} {{ quote(email) }} {{ if confirm != "" { quote(confirm) } else { "" } }}

# part: files
# Writes again each object of the files bucket of the reference deployment on `host` whose
# version at `moment` isn't its current one, as one deleted or replaced since, such as by someone
# who holds the server, from the version that the bucket kept, and deletes nothing (FILES-028,
# OPS-22). `moment` is a time with its offset from UTC, as `just restore` takes one. It runs the
# API's subcommand `restore-files` with the image of the color that serves.
# docs/operations/deploy.md says when to run it.
[doc("Writes back what was deleted in a server's files bucket since a moment")]
[group('server')]
restore-files host moment:
    {{ xtask }} restore-files {{ host }} {{ quote(moment) }}
# end part: files

# part: workspace_setup
# Creates the workspace `name` on the reference deployment on `host`, owned by the account that
# holds `email` (WORKSPACES-023, ADR-0065). With email on, it creates that account, named
# `owner_name`, when no account holds the address, and tells the address how its owner signs in;
# with email off, the owner registers first. It runs the API's subcommand `setup-workspace` with
# the image of the color that serves, and exits 1, changing nothing, when the subcommand sets
# nothing up, for a reason that its help gives (WORKSPACES-028). docs/operations/deploy.md says
# when to run it.
[doc("Sets up a workspace for its owner on a server")]
[group('server')]
setup-workspace host name email owner_name="":
    {{ xtask }} setup-workspace {{ host }} {{ quote(name) }} {{ quote(email) }} {{ if owner_name != "" { quote(owner_name) } else { "" } }}
# end part: workspace_setup

# part: superadmins
# Makes the account that holds `email` a superadmin of the reference deployment on `host`, with
# `add` as `change`, or ends its being one, with `remove` (SUPERADMINS-001, ADR-0062); with `list`,
# and no `email`, shows the deployment's superadmins, each with the address of their account
# (SUPERADMINS-008). What a superadmin sees and does is in docs/spec/superadmins.md, and no
# route makes one. With email on,
# only an account that has proved the address becomes one, and a superadmin's routes serve it
# once it has an authenticator app. It runs the API's subcommand `superadmin` with the image of
# the color that serves, and a change that changes nothing exits 1, with a line that says why,
# such as that no account holds the address. docs/operations/deploy.md says when to run it.
[doc("Makes an account a superadmin on a server, ends its being one, or lists them")]
[group('server')]
superadmin host change email="":
    {{ xtask }} superadmin {{ host }} {{ quote(change) }} {{ if email != "" { quote(email) } else { "" } }}
# end part: superadmins
