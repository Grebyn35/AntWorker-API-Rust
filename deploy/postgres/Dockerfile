# syntax=docker/dockerfile:1.27.1@sha256:4edf897a3ffa55b89f906fc8cc78afdb3f1834cc9c7083565e611a8a7d5fe99e

# The reference deployment's Postgres (ADR-0044): the official image, with pgBackRest, which archives
# the write-ahead log and takes the base backups to a bucket off the server (OPS-15).
# `just image` builds it for linux/amd64 and linux/arm64, beside the API's image (OPS-12), and
# docs/operations/backups.md describes how the deployment runs it.
FROM postgres:18.6@sha256:e3d24f6906d0760bf4da0dae872415391ededefad23fd471c47dc53b0ddf3c42

# pgBackRest comes from the PostgreSQL Global Development Group's repository, which the official
# image already trusts, at an exact version. ca-certificates holds the certificate authorities
# that a bucket's certificate is checked against, unless the deployment names an authority of its
# own (OPS-17); the official image has none. jq reads pgBackRest's info for the retention that
# keeps the backups restores started from (retention.jq). zlib1g comes from Debian's security
# updates at 1.3.1-1+deb13u1, which fixes CVE-2026-76844 and CVE-2026-85091, rated high, in the
# 1.3.1-1+b1 that the official image's build holds (OPS-13). The C library's four packages come
# from Debian's update at 2.41-12+deb13u5, which fixes CVE-2026-5435 and CVE-2026-19499, rated
# high, in the 2.41-12+deb13u4 that the build holds. The four packages of the Kerberos libraries,
# which the server and psql load, come from Debian's security updates at 1.21.3-5+deb13u2, which
# fixes CVE-2026-112314, CVE-2026-112320 to CVE-2026-112323 and CVE-2026-119079, rated high, in
# the 1.21.3-5+deb13u1 that the build holds. OpenSSL's three packages, whose library the server
# and psql load, come from Debian's security updates at 3.5.10-1~deb13u1, which fixes
# CVE-2026-84786, CVE-2026-88823, CVE-2026-95691, CVE-2026-95692, CVE-2026-107493,
# CVE-2026-107494, CVE-2026-107496, CVE-2026-121482 and CVE-2026-124709, rated high, in the
# 3.5.7-1~deb13u3 that the build holds. The build fails once the official image holds one of the
# four fixes, so each leaves the install with the update of the digest that brings it.
RUN if dpkg --compare-versions "$(dpkg-query --show --showformat='${Version}' zlib1g)" ge 1:1.3.dfsg+really1.3.1-1+deb13u1; then \
        echo "postgres:18.6 holds zlib1g 1.3.1-1+deb13u1 or later: remove it from this install" >&2; exit 1; \
    fi \
    && if dpkg --compare-versions "$(dpkg-query --show --showformat='${Version}' libc6)" ge 2.41-12+deb13u5; then \
        echo "postgres:18.6 holds libc6 2.41-12+deb13u5 or later: remove the C library's packages from this install" >&2; exit 1; \
    fi \
    && if dpkg --compare-versions "$(dpkg-query --show --showformat='${Version}' libkrb5-3)" ge 1.21.3-5+deb13u2; then \
        echo "postgres:18.6 holds libkrb5-3 1.21.3-5+deb13u2 or later: remove the Kerberos libraries' packages from this install" >&2; exit 1; \
    fi \
    && if dpkg --compare-versions "$(dpkg-query --show --showformat='${Version}' libssl3t64)" ge 3.5.10-1~deb13u1; then \
        echo "postgres:18.6 holds libssl3t64 3.5.10-1~deb13u1 or later: remove OpenSSL's packages from this install" >&2; exit 1; \
    fi \
    && apt-get update \
    && apt-get install --yes --no-install-recommends pgbackrest=2.59.3-1.pgdg13+1 ca-certificates=20250419+deb13u1 jq=1.7.1-6+deb13u4 zlib1g=1:1.3.dfsg+really1.3.1-1+deb13u1 \
        libc6=2.41-12+deb13u5 libc-bin=2.41-12+deb13u5 libc-l10n=2.41-12+deb13u5 locales=2.41-12+deb13u5 \
        libkrb5-3=1.21.3-5+deb13u2 libgssapi-krb5-2=1.21.3-5+deb13u2 libk5crypto3=1.21.3-5+deb13u2 libkrb5support0=1.21.3-5+deb13u2 \
        libssl3t64=3.5.10-1~deb13u1 openssl=3.5.10-1~deb13u1 openssl-provider-legacy=3.5.10-1~deb13u1 \
    && rm -rf /var/lib/apt/lists/* /var/log/apt /var/log/dpkg.log /var/cache/apt/*.bin

COPY pgbackrest.conf /etc/pgbackrest/pgbackrest.conf
COPY retention.jq /usr/local/lib/pgbackrest/retention.jq
COPY --chmod=0755 bin/ /usr/local/bin/
# The status directory, a volume that the backups share with the collector, belongs to the user
# that Postgres and pgBackRest run as.
RUN install --directory --owner=postgres --group=postgres /var/lib/backup-status
# Postgres's own programs come first on the PATH, before their names in /usr/bin, which run
# Debian's pg_wrapper: a Perl script that picks among the installed versions of Postgres, of which
# the image has one. Where the image runs through QEMU, as on a machine of another platform,
# Perl's start makes each psql, and each health check's pg_isready, take about a second of a
# processor, not a tenth.
ENV PATH=/usr/lib/postgresql/$PG_MAJOR/bin:$PATH
