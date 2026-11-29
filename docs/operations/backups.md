# Backups

The reference deployment's bundled Postgres is backed up continuously, to a bucket off its server, so that losing the server loses at most about a minute of data, and a restore can return the database to any moment before a mistake (ADR-0044, OPS-15). This document says what is backed up, the recovery targets, what the bucket needs, how to take a backup and restore one, and what to keep off the server. With a managed database, its provider backs it up instead ([below](#a-managed-database)). [deploy.md](deploy.md) describes the deployment. An ID in parentheses names what a sentence follows: a rule of the [standards](../standards/README.md), such as OPS-15, a behavior of a [spec](../spec/README.md), such as AUTH-072, or an architecture decision record (ADR), such as ADR-0044, in [`docs/adr/`](../adr/). The [glossary](../architecture.md#11-glossary) defines the terms these documents share.

## What is backed up

pgBackRest, in the release's Postgres image, backs up the bundled database in two ways:

- **The write-ahead log**, Postgres's record of every change, is archived to the bucket as each segment of it, 16 megabytes, fills, and at least once a minute while the database changes: Postgres runs `pgbackrest archive-push` for each segment, and keeps the segment until the archive succeeds.
- **Base backups**, copies of the whole database, are taken by the `backup` service every day at `BACKUP_HOUR` o'clock UTC: a full backup on Sundays, and a differential one, of what changed since the last full backup, on the other days. The first deploy that runs the bundled database takes the first full backup.

A restore starts from a base backup that ended before the moment it restores to, the latest on the timeline the database had then, as [Restoring](#restoring) says, and replays the archived log up to that moment. The bucket keeps the backups and the log that reach back `BACKUP_RETENTION_DAYS` days: a full backup expires only once a newer one is that old, so the full backups that `just backup` and the restores take never shorten the reach. That rule, pgBackRest's, reads no timelines, which a restore that went back past a full backup needs: the moments of the restored timeline before its first backup ends replay from the backup the restore started from, whose next full backup lies on the timeline the restore abandoned, and may be most of the retention old already. So a restore marks the full backup it starts from in the bucket, with the annotation `restore-<time>`, a note that pgBackRest keeps with the backup, where it outlives the server. Each backup, and each `expire`, pgBackRest's deletion of what retention lets go, then keeps that backup, and the log after it, until a backup taken after the restore is `BACKUP_RETENTION_DAYS` old: the `pgbackrest` wrapper raises the retention it gives pgBackRest as far as that takes, and names each backup it keeps so. [deploy/settings.env.example](../../deploy/settings.env.example) gives the defaults of `BACKUP_RETENTION_DAYS` and `BACKUP_HOUR`.

pgBackRest compresses everything with zstd, and encrypts it before it leaves the server, under the passphrase in `secrets/backup_cipher_pass` (OPS-17), with AES-256 in cipher block chaining (CBC) mode, the cipher that [deploy/postgres/pgbackrest.conf](../../deploy/postgres/pgbackrest.conf) names. A file that it encrypts under a passphrase starts with a salt, and its key comes from the two by one round of SHA-1, as OpenSSL's `enc` derives one; no message authentication code follows the file. The passphrase that the setup generates is 24 random bytes, so nothing rests on how slow that derivation is: give one as long, if you type your own. The bucket's provider sees nothing it can read.

The backups don't hold the deployment's settings and secrets, which the next sections say to keep elsewhere, nor the observability stack's metrics, logs and traces, which a new server starts without. Caddy obtains new certificates on its own.
Nor do they hold the bytes of the files users upload, which stay in their own bucket, off the server ([deploy.md](deploy.md#the-files-bucket)): `just restore-files` writes back those deleted or replaced since a moment ([deploy.md](deploy.md#writing-deleted-files-back)). <!-- part: files -->

## Recovery targets

| Target | The reference deployment's |
|---|---|
| Data lost when the server is lost | At most the changes of the last minute, plus however long the last archive took to reach the bucket |
| Moments a restore reaches | Every moment until the restore begins, those while an earlier restore ran included, from the latest of three: `BACKUP_RETENTION_DAYS` days ago, the first deploy that ran the bundled database, and the full backup that ended the last restore [from backups that were deleted](#restoring-from-backups-that-were-deleted). A moment that no commit or rollback the bucket holds follows on its timeline, such as one after the last change that a lost server archived, is reached as of the timeline's end in the bucket, which the restore names. What the server hadn't archived is lost, as the row above says |
| Time a restore takes | The wait for the second check of step 1 of [Restoring](#restoring), as long as one segment of the log takes to reach the bucket, then the time to download the base backup it starts from, and to replay the log from it to the moment, which the daily base backup bounds to a day of changes. A moment that no commit or rollback the bucket holds follows on its timeline takes a second restore of the backup and a second replay, as step 3 says. The API is down meanwhile, until step 4 starts the replicas again. The first check waits as long before that, while the API serves |

The time a restore takes grows with the database and with its rate of change, so measure it on the server. For scale: on a server with 2 virtual CPUs and 4 gigabytes of memory, a restore of the latest state of a database of 30 megabytes, from a bucket at Backblaze B2, took 48 seconds from the task's start to its end, and the API was unavailable for 25 of them: restoring the data took 6 seconds, and the second check, the record of the timeline, stopping and starting the services, the replay and `migrate` the rest. The first check ran before that, and the full backup that ends a restore after it, in 8 seconds, both while the API served. A restore to a moment, and one with `--bucket-as-of`, took 46 and 42 seconds there, with the API unavailable for 24 and 23.

## The bucket

The bucket is any provider's that speaks the S3 protocol over HTTPS, on another machine than the server. Give it:

- encryption at rest, which most providers apply to every bucket;
- a key pair that reaches only this bucket, in `secrets/backup_s3_key` and `secrets/backup_s3_key_secret`, with which pgBackRest signs each request, by S3's Signature Version 4;
- the settings `BACKUP_S3_ENDPOINT`, `BACKUP_S3_REGION` and `BACKUP_S3_BUCKET`, and `BACKUP_S3_URI_STYLE=path` for a provider whose bucket names don't appear in its host names, which [deploy/settings.env.example](../../deploy/settings.env.example) describes.

pgBackRest manages what the bucket holds, and deletes the backups that retention lets go, so set no lifecycle rule that deletes the bucket's current files. Like every bucket of the deployment, it keeps what is deleted in it for `BUCKETS_KEEP_DELETED_DAYS` days, where its key pair on the server can't remove it, which `just server-check` checks ([deploy.md](deploy.md#what-a-server-needs), OPS-22): a backup that retention lets go, or that someone who holds the server deletes, stays in the bucket that many days longer, so the bucket stores what retention keeps, and what was deleted in those days. With `BUCKETS_KEEP_DELETED_DAYS=0`, its key pair can remove what it keeps, and it keeps no version for more than a day. A bucket of the operator's own, whose certificate a private authority signed, is trusted through that authority's certificate in `certs/backup-ca.crt` of the deployment's directory.

## Taking a backup

```
just backup production
```

takes a full base backup at once, such as before a change that's hard to undo. It doesn't stop the API. `production` is the server's `Host` in `~/.ssh/config`, as [deploy.md](deploy.md#setting-up-a-server) says, or its `user@address`.

## Restoring

```
just restore production "2026-10-25 10:41:31+00"
```

restores the database as it stood at that moment, a time with its offset from UTC, to the microsecond at most. Without a moment, `just restore production` restores the latest state the backups hold. The restored database lacks every change committed after the moment, not only the mistake's.

In step 4, a restore runs `migrate` from the release whose replicas serve, which applies each of that release's migrations that the restored database hasn't recorded. So a restore to a moment before one of them ran applies it again. To undo what a migration did, first deploy an earlier release that lacks it, as [Rolling back](deploy.md#rolling-back) says, and restore once that release's replicas serve.

Each restore begins a timeline, Postgres's name for a history of the database that branches off at a restore, so a database that was restored has had several timelines, and a moment belongs to the timeline that was live then: the newest one that had begun. A restore records in the bucket when its timeline begins, as step 1 says, to the microsecond, by the server's clock, which Postgres stamps each commit with; one from [backups that were deleted](#restoring-from-backups-that-were-deleted) records none, and begins the bucket's backups anew. A restore first reads, on your machine, what the bucket records of them, and picks the timeline live at its moment, or the latest one for the latest state. It then picks the latest backup that ended before the moment on that timeline, or on a timeline it descends from, before it branched off, and says which. Before anything stops, whatever its options, it refuses a bucket it can't read, a moment that no such backup reaches, and one that the server's clock hasn't reached. It also refuses a moment whose timeline the bucket can't tell. That happens when the bucket holds a timeline whose beginning no backup records, as when a restore couldn't record the beginning of the timeline that Postgres began, and a backup from before that timeline: a moment before every later timeline's recorded beginning could be on that timeline or before it. The latest state still restores. The restore then runs on the server, through the `deploy.sh` that the last deploy installed:

1. Before anything stops, pgBackRest's check ends the segment of the log that Postgres writes, and waits until it reaches the bucket. If the check fails on the database the bucket backs up, as when its log doesn't reach the bucket, the restore shows pgBackRest's error and refuses: restoring would leave the changes that the bucket lacks only in the data that step 2 moves aside, while the API serves the restored database, and no restore could undo it. Fix what the error names, as for [BackupArchivingFailing](runbooks.md#backuparchivingfailing), and restore again; or restore anyway with `--allow-unarchived`, as `just restore production --allow-unarchived`.

   The restore then stops the `backup` service, so that no `expire` runs, and marks the full backup it starts from in the bucket, as [What is backed up](#what-is-backed-up) says. If the mark fails, as when the bucket stops answering, or when an `expire` removed that backup after the restore planned it, the restore refuses, whatever its options, before the replicas stop, so an API that served serves throughout; it starts the `backup` service again when Postgres runs the database it found, and otherwise starts nothing, since the `backup` service depends on Postgres, whose start would then start it on what a restore that failed left. Restore again once the bucket answers. A restore that refuses or fails later leaves its mark, which keeps the backup as a restore's does.

   The restore then stops the API's replicas. Once the check has passed, it commits a transaction that changes nothing, which a second check archives: a replay to a moment stops before the first commit or rollback after the moment, so that commit lets a restore to any moment before it, one after the last change included, replay the log once, rather than twice, as step 3 does for a moment that neither follows. If the transaction or the second check fails, as when the log stops reaching the bucket after the first check, the restore starts the replicas and the `backup` service again, with the database as it found it, and refuses, unless `--allow-unarchived` lets it go on. In two cases, the restore goes on and nothing commits. On a database that the bucket doesn't back up, as on a new server, the check fails without stopping the restore. With Postgres not running, as after a restore whose database couldn't start, or still replaying the log, as after a restore that failed during its replay, nothing is checked: a database in recovery takes no writes, and holds only what the bucket gave it. Whatever it found, the restore then records in the bucket that the timeline it begins in step 3 begins now, once nothing commits on the database it replaces, and names that moment:

   ```
   deploy: the bucket records that timeline 2, which the restore begins, begins at 2026-10-25 10:41:33.402118+00
   ```

   The record is an annotation of the newest full backup, which pgBackRest expires after every older backup, so it outlives every backup that reaches a moment before the timeline began; a timeline that no backup records the beginning of any longer began, for a restore's plan, before every backup the bucket holds. If the record fails, as when the bucket stops answering, the restore starts the replicas and the `backup` service again, when Postgres runs the database it found, and refuses, whatever its options: without the record, a later restore would put the moments before this one on its timeline. It then stops Postgres. Until the replicas start again, in step 4, Caddy answers each request with the 503 problem `request.unavailable` and `Retry-After` (OPS-05).
2. It moves the data directory aside, to `before-restore-<time>` in the volume `deployment_postgres`, and restores into a new, empty one. Postgres starts only after the restore succeeds; on an empty directory it would create an empty database.
3. It starts Postgres, which replays the archived log from that backup up to the moment, along that timeline, then begins a new timeline, so the log it archives from then on never mixes with the log it replaced. If no commit or rollback that the bucket holds follows the moment on that timeline, as for a moment while an earlier restore ran, after the moment it named and before the moment it recorded as its timeline's beginning, or one after a lost server's last archived change, Postgres ends the replay with an error, without reaching the moment. Nothing the bucket holds changed after the moment on that timeline, so the database stood then as at the timeline's end: the restore restores the backup again, has Postgres replay the timeline to its end, and names the time of the last commit it replayed, or, when it replayed none, the backup it started from. The restore waits for each replay as long as it advances, however long that takes. A segment of the log that the bucket doesn't hold is the end of what the bucket holds, where the replay ends; one that the bucket holds but pgBackRest can't fetch, as when the bucket stops answering, ends Postgres's start with pgBackRest's error, and the restore fails, rather than ending the replay there and serving the database as it stood before that segment: the image's `pgbackrest` wrapper passes Postgres every error of pgBackRest's `archive-get` as one that ends the recovery.
4. It runs `migrate` with the live release, the one whose replicas served when the restore began, and starts those replicas again. With no replica serving, as on a new server, or after a restore that failed in step 2 or 3, it does neither, and the API stays down until the next deploy.
5. It takes a full backup of the restored database, while the API serves if step 4 started its replicas, as the scheduled backups do, so a later restore starts from the restored database's timeline; Postgres archives what the replicas write meanwhile. If that backup fails, the restore starts the `backup` service again and says so: take one with `just backup`. Otherwise it starts the `backup` service again, and says `deploy: restored the database`, with the moment it was given, if any, and the one that undoes it, if it named one.

CI runs each restore that OPS-15 names.

A restore that went back too far, or shouldn't have run, is undone by another once it has named a moment: the backups still reach every moment that it went back past, up to the moment its transaction of step 1 began, and a restore to that moment returns the database to how the restore found it. Once the second check of step 1 passes, the restore names that moment, and names it again once it has restored the database:

```
deploy: a restore to 2026-10-25 10:41:31.913582+00 undoes this one
```

Keep that moment: only the restore's output shows it. A restore to a moment after the one this restore names, up to the one it records as its timeline's beginning, returns the database to how the restore found it as well: nothing commits on the database it replaces after its transaction, so step 3 replays that database's timeline to the transaction. A moment after its timeline began reaches the restored database as it stood then. A restore on a new server, one that `--allow-unarchived` let go on, one that finds Postgres not running, or still replaying the log, and one with `--bucket-as-of` name no moment that undoes them. The data that the restore replaced also stays in the volume, and `just status` lists it, with its size, until it's removed: no deploy removes it (ADR-0057). Once the restored database is right, remove it on the server, with the name the restore printed:

```
docker run --rm --volume deployment_postgres:/data --entrypoint rm "$(sed -n 's/^POSTGRES_IMAGE=//p' ~/deployment/state/deploy.env)" -r /data/18/before-restore-20261025T104131Z
```

A restore that fails once it moved the data directory aside leaves the API down, and its output says where and why. A restore that is run again then finds no replica serving, so it starts none, as step 4 says: once it ends, deploy the live release again.

- **Before the restored database starts**, as when pgBackRest can't restore it, Postgres is stopped, or keeps failing to start. Fix the cause, such as a disk too full for the restored data, and run the restore again, which moves aside what it finds in turn. Or go back to the data as it was before the restore: stop Postgres, put the directory back, and deploy the live release again, which starts Postgres:

  ```
  docker stop deployment-postgres-1 && docker run --rm --volume deployment_postgres:/data --entrypoint sh "$(sed -n 's/^POSTGRES_IMAGE=//p' ~/deployment/state/deploy.env)" -c 'rm -rf /data/18/docker && mv /data/18/before-restore-20261025T104131Z /data/18/docker'
  ```
- **When Postgres can't fetch a segment of the log from the bucket,** the restore shows the end of Postgres's log, with pgBackRest's error. Postgres tries its start again meanwhile, and may finish the replay itself once the bucket answers; either way, once the bucket answers, run the restore again.
- **When the replay hasn't advanced for 10 minutes,** the restore stops waiting, and shows the end of Postgres's log. Fix what the log names, and run the restore again.
- **When Postgres begins another timeline than the one whose beginning the restore recorded,** which only a bucket that changes while the restore runs, as when another server restores into it, brings about, the restore records the same beginning for the timeline Postgres began, and goes on. If that record fails, it stops there. Once the bucket answers, restore the latest state, which records its own timeline's beginning, and stop what else writes to the bucket.
- **In `migrate`, or while the replicas start,** Postgres runs the restored database. Fix the cause, and deploy the live release again.

Putting the data back by hand is for a restore whose database didn't start only: once Postgres runs the restored database, the backups follow it, so undo the restore with another, as above.

### Restoring onto a new server

After losing the server, set up a new one with `just server-setup`, as [deploy.md](deploy.md#setting-up-a-server) says, answering with the lost server's settings, its backups' bucket's key pair, its copies of `backup_cipher_pass` and `postgres_password`, which the restored database keeps, and of `encryption_keys`, whose keys the restored rows' secrets are stored under. Then deploy the release that the lost server ran, whose version you kept ([below](#what-to-keep-off-the-server)).
The answers hold its files bucket's key pair too, since the restored rows' files are in that bucket. <!-- part: files -->
The deploy stops before its replicas start, because the new server's database, which Postgres has just created empty, isn't the one whose backups the bucket holds: pgBackRest refuses it, and the deploy fails with a line that begins `deploy: the backup bucket holds the backups of another database`. Then run `just restore` without a moment, which runs the `deploy.sh` that this deploy installed, since the new server held none for it to put back. No replica serves, so the restore runs no `migrate`, and the API stays down until you run `just deploy` again. CI does the same, on a new server of its own set up from a lost one's settings, secrets and bucket, and checks that the first deploy stops before any replica starts, and that the deploy after the restore serves the lost server's data (OPS-15).

### Restoring from backups that were deleted

Whoever holds the server holds the key pair of the backups' bucket, and can delete what the bucket holds, or replace it, but not the versions that the bucket keeps of it for `BUCKETS_KEEP_DELETED_DAYS` days ([deploy.md](deploy.md#what-a-server-needs), OPS-22). Within those days,

```
just restore production "" --bucket-as-of "2026-10-25 10:30:00+00"
```

restores the database from the backups as the bucket held them at that time, whatever it holds now: the latest state that they hold, or, with a moment in place of `""`, the database as it stood at that moment. The time has its offset from UTC, as a moment has, and is read to the second, by the bucket's clock, which stamps each object as it is written. Choose one before the first deletion.

It restores as [Restoring](#restoring) says, but for what follows from reading backups that the bucket doesn't hold now:

- It refuses, before anything stops, a time that the server's clock hasn't reached, a moment after the time, a time at which the bucket held no backup, and a deployment whose `BUCKETS_KEEP_DELETED_DAYS` is 0. `--allow-unarchived` has nothing to allow beside it, and is refused.
- It checks nothing of the database that it replaces, marks no backup and records no timeline's beginning in the bucket, and names no moment that undoes it. The data that it replaces moves aside, as step 2 says.
- Once pgBackRest has restored the data, and before Postgres starts on it, pgBackRest deletes its stanza, its record of the database with the backups and the log, from the bucket, by name, so the bucket keeps what it held as it kept what was deleted before. Once Postgres has replayed the log, pgBackRest creates the stanza again, and the full backup of step 5 is the first that the bucket holds. Between the two, Postgres has no stanza to archive its log to, and each attempt fails, with pgBackRest's `unable to find a valid repository`, until the stanza is there: `just status` then shows `archive last failed` at the restore's own time, before its `log last archived`. Postgres numbers the timeline that the restore begins one past the newest that the bucket held at the time, and an earlier restore may have begun a timeline of that number in what the bucket holds now, to whose log pgBackRest refuses to add another's.
- The restores that follow reach back to that full backup. A moment before it is reached by another restore with `--bucket-as-of`, from what the bucket held before this one, for as long as the bucket keeps it.
- If pgBackRest can't create the stanza, as when the bucket stops answering, the restore stops there, with the API down and Postgres running the restored database: once the bucket answers, deploy the live release again, which creates the stanza and takes the first backup.

After the loss of the server too, set up a new one as [Restoring onto a new server](#restoring-onto-a-new-server) says, and give its buckets new key pairs, since whoever held the lost server held the old ones. A bucket whose backups were all deleted holds none of another database, so the new server's first deploy doesn't stop: it serves a database of the new server's own, and begins its backups in the bucket. The restore with `--bucket-as-of` then replaces that database, and runs `bootstrap` before `migrate`, as a deploy does, which sets the passwords of the restored database's roles from the new server's URLs.

The files' bytes that were deleted with the backups come back from their own bucket, with `just restore-files` ([deploy.md](deploy.md#writing-deleted-files-back)). <!-- part: files -->

CI drops a deployment's table, and deletes its backups and its log with the bucket's key pair, restores from the backups as the bucket held them before, to a moment and then to the latest state that they hold, and restores to a later moment from the backups that the bucket then holds; and it restores them on a new server, whose first deploy served a database of its own (OPS-22).

## What to keep off the server

Keep a copy of these where the server's loss doesn't reach them, such as a password manager:

- **`secrets/backup_cipher_pass`.** Without it, no backup can be read, by you or anyone else.
- **`secrets/encryption_keys`**, with every version under which a moment that a restore reaches stored a secret ([the encryption keys](deploy.md#the-encryption-keys)). Without a version, the API refuses to start on a database that holds a secret under it; without the key the version had, no stored authenticator app can be read, and each user who has one signs in again only once the operator removes it (AUTH-066, AUTH-072).
- **`secrets/postgres_password`**, the database's superuser password, which a restored database keeps. `bootstrap` sets the other roles' passwords from the URLs that the deploy writes.
- **The version of the release that serves**, which `just status` shows, for a new server to deploy ([Restoring onto a new server](#restoring-onto-a-new-server)).
- **The key pair of the backups' bucket**, **`settings.env`**, and the other secrets that `just server-setup` asks for, unless you can make them again, as a provider makes a new key pair for its bucket, or as `just server-setup` writes `settings.env` again from your answers.
  The files bucket's key pair too. <!-- part: files -->

## Alerts

Two alerts watch the backups, from the times that the `pgbackrest` wrapper and the `backup` service set on files of the volume `deployment_backup-status`, which the collector reads (OBS-14). With `TELEMETRY=off`, no collector runs, so nothing watches the backups: `just status <host>` shows when they last succeeded, and `just logs <host> backup` their errors.

- [BackupArchivingFailing](runbooks.md#backuparchivingfailing) pages when an archive of the write-ahead log has failed more recently than one succeeded, for five minutes.
- [BaseBackupTooOld](runbooks.md#basebackuptooold) opens a ticket when no base backup has completed for 26 hours and 10 minutes.

An alert notifies no one until its severity, `page` or `ticket`, reaches an integration, as [observability.md](observability.md#alerts) says.

## A managed database

With `DATABASE=managed`, the deployment runs no Postgres, and backs nothing up. The provider must provide point-in-time recovery, for as long as you need to reach back, which every major provider offers, such as Amazon Relational Database Service (RDS), Google Cloud SQL, Azure Database for PostgreSQL and Neon (OPS-15). It must also encrypt what it stores (OPS-17): where a provider makes that a choice, such as when an RDS instance is created, choose it. A provider restores into a new database, with a new address: give its URLs to `just server-setup`, and deploy again.
