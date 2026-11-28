# ADR-0101: The bundled files bucket's copy goes through a queue, encrypted by rclone

## Context

The bundled files bucket of ADR-0098 copies each object, continuously, to a bucket off the server. The copy leaves the server, so it is encrypted before it leaves, as the backups are. Only the API knows when an object may leave the copy, once the delay of ADR-0093 has passed, so a tool that mirrored the bucket would empty the copy from the empty bucket of a new server.

The alternatives were:

- SeaweedFS's `filer.backup`, which follows the bucket's changes but writes the bytes to the copy as they are, since none of its destinations encrypts;
- encryption in the API, which SEC-16 forbids it to build, or the `age` crate's, which would add 85 crates to the lock file and calls itself beta;
- rclone's S3 server in front of the copy, which rclone calls experimental, and which holds a listing of the bucket in memory;
- rclone comparing the two buckets at each pass, whose listing grows with the bucket, and with it the delay of each copy.

## Decision

`Storage::put` writes each object a second time, under the prefix `copy-queue/`, and the deployment's service `files-copy` moves what the queue holds to the copy's bucket with rclone, whose `crypt` encrypts each object before it leaves the server and keeps the object's key as it is. The API deletes an object from the copy when it deletes it from the bucket, and lists both buckets when it looks for objects that no row names. So only the API's deletion of bytes, once the delay has passed, removes an object from the copy, and a bucket that starts empty, as a new server's does, can't empty it.

## Consequences

- Every upload writes its bytes twice on the server, and the copier runs beside the bucket.
- The copy's provider holds only encrypted bytes, under the keys that the API gave them, so the API deletes from the copy by key.
- The passphrase of the copy's encryption is one more secret of the deployment, and a deploy recreates the copier once it changes (ADR-0103).

## Status

Superseded by ADR-0106.
