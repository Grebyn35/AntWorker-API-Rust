# ADR-0096: An upload's body is the file's bytes, read after authorization

## Context

An upload carries a file's bytes, up to `FILE_MAX_BYTES`, and its name. A replica holds a body in memory while it checks, scans and stores it, so it must refuse a caller who may not upload before it reads their body, and bound how many bodies it holds at once. The upload's object is written to the bucket, another system, which no transaction may wait on (DATA-21).

The alternatives were:

- a multipart form, whose parts a route would buffer and parse before it could refuse a caller;
- the name in the query, which the access logs of proxies would keep.

## Decision

An upload's body is the file's bytes alone, sent as `application/octet-stream`, with its name in `Content-Disposition` (FILES-002, PLATFORM-075). The route reads the body only through `platform`'s `Upload`, in one of the turns that a replica gives uploads at once (PLATFORM-074), and an upload to a workspace reads it only once `Authorize::check` has authorized the caller (PLATFORM-073, FILES-006). It writes the object outside any transaction, then the unit of work that records the row commits, authorizing a workspace's uploader again first (the files spec's Uploading).

An object whose row never commits is left to the jobs of ADR-0093. The route doesn't delete it: when a commit's answer is lost, the row may exist, and deleting its object would leave a row without bytes.

## Consequences

- A caller who may not upload as the upload starts is refused with their body unread (FILES-006, FILES-016).
- A client sends a file as it is, with no form to build, and a name outside ASCII in `filename*`, as RFC 8187 encodes it.
- An upload may wait for a turn, within its route's timeout, before its body is read.
- An upload that fails after its write leaves an object in the bucket, whose bytes go only after the delay.
- The fingerprint of a keyed upload covers its `Content-Disposition`, so a retry under another name is another request (API-12).

## Status

Accepted.
