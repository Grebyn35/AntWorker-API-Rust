# ADR-0107: Uploads hold at most 20 MiB and are scanned before they're stored

## Context

Level 2 of the Application Security Verification Standard (ASVS) asks that files from untrusted sources be scanned by an antivirus, so that known malicious content isn't served (requirement 5.4.3). The scanner, ClamAV's daemon, scans a Word, Excel or PowerPoint file at about 0.9 seconds a MiB, on one processor, since it scans every member of the archive: 100 MiB, which the first build of uploads allowed, couldn't be scanned within the upload route's 60 seconds, beside the body's transfer and the bucket's write.

The alternatives, to keep 100 MiB, were:

- scanning after storing, with a file that reads as being checked until its scan passes, which every client would show, and an infected file removed after it was accepted;
- a longer upload timeout, of about 3 minutes, which each deploy's drain would wait for, while a replica holds up to 4 large bodies in memory that long.

## Decision

An upload holds at most `FILE_MAX_BYTES`, 10 MiB by default, which a deployment may set from 1 byte up to 20 MiB (FILES-004). Every upload is scanned for malware after its kind's check and before its write, within its route's 60 seconds, and one in which the scanner finds a signature, or whose contents pass what the scanner scans whole, is refused and stores nothing (FILES-005, the files spec's Scanning).

## Consequences

- No file is stored unscanned, and no client shows a file that waits for its scan.
- 20 MiB of a Word, Excel or PowerPoint file take about 19 seconds to scan, within the route's 60 seconds, which the files spec's Scanning works out with the body's transfer and the bucket's write.
- A deployment with uploads runs the scanner, which holds about 1 gigabyte of memory, and 2 while it loads new signatures (deploy.md's The scanner).
- A product that needs larger files needs uploads straight to the bucket, with a design of their own for the scan.

## Status

Accepted.
