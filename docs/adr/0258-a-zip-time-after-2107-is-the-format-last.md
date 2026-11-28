# ADR-0258: A time after 2107 goes into a ZIP entry as the format's last

## Context

`archive::Layout` gives each entry of a ZIP archive the time that it is given (PLATFORM-083), which goes into the date and time fields that the ZIP format defines, in UTC, to the even second. Those fields hold the years 1980 to 2107. A time before 1980 went in as 1980's first moment, and a time after 2107 needed a rule of its own.

The alternative was to keep the time's own month, day and clock with the year 2107, which names a moment that the time isn't.

## Decision

A time after 2107 goes into a ZIP archive's entries as the last moment that the format holds, 23:59:58 on 31 December 2107, as one before 1980 goes in as 1980's first (the platform spec's Design of archives, PLATFORM-083).

## Consequences

- An entry's time is the time it was given, to the even second, or, outside the years that the format holds, the nearest moment that the format holds, never a date that joins the time's month and day to another year.
- A reader that shows the time of an entry given a time after 2107 shows the end of 2107, not the time that the API gave.

## Status

Accepted.
