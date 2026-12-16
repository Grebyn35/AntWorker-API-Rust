# syntax=docker/dockerfile:1.27.1@sha256:4edf897a3ffa55b89f906fc8cc78afdb3f1834cc9c7083565e611a8a7d5fe99e

# The reference deployment's Postgres (ADR-0044): the official image, with pgBackRest, which archives
# the write-ahead log and takes the base backups to a bucket off the server (OPS-15), and the
# license texts of the programs that the official image holds outside its packages (OPS-24).
# `just image` builds it for linux/amd64 and linux/arm64, beside the API's image (OPS-12), and
# docs/operations/backups.md describes how the deployment runs it.
FROM postgres:18.6@sha256:e3d24f6906d0760bf4da0dae872415391ededefad23fd471c47dc53b0ddf3c42

# The license texts (OPS-24), each at the commit of the version that the official image holds:
# gosu 1.19, which records Go 1.24.6 and the modules github.com/moby/sys/user v0.1.0 and
# golang.org/x/sys v0.1.0; the entry point's scripts, as docker-library/postgres holds them at
# 4f9ced00; and debuerreotype 0.17's. `a+rX` lets every user read each file, and list and enter
# each directory that an ADD creates, which takes the mode that --chmod gives.
ADD --checksum=sha256:cfc7749b96f63bd31c3c42b5c471bf756814053e847c10f3eb003417bc523d30 --chmod=a+rX https://raw.githubusercontent.com/tianon/gosu/6456aaa0f3c854d199d0f037f068eb97515b7513/LICENSE /licenses/gosu/github.com/tianon/gosu@v1.19.0/LICENSE
ADD --checksum=sha256:911f8f5782931320f5b8d1160a76365b83aea6447ee6c04fa6d5591467db9dad --chmod=a+rX https://raw.githubusercontent.com/golang/go/7f36edc26d4e3becb6d9c9008ff00f260bb19055/LICENSE /licenses/gosu/go1.24.6/LICENSE
ADD --checksum=sha256:cfc7749b96f63bd31c3c42b5c471bf756814053e847c10f3eb003417bc523d30 --chmod=a+rX https://raw.githubusercontent.com/moby/sys/c0711cde08c8fa33857a2c28721659267f49b5e2/LICENSE /licenses/gosu/github.com/moby/sys/user@v0.1.0/LICENSE
ADD --checksum=sha256:2d36597f7117c38b006835ae7f537487207d8ec407aa9d9980794b2030cbc067 --chmod=a+rX https://raw.githubusercontent.com/golang/sys/95e765b1cc43ac521bd4fd501e00774e34401449/LICENSE /licenses/gosu/golang.org/x/sys@v0.1.0/LICENSE
ADD --checksum=sha256:87ffd2c45e3f90cfa3407b5c40ef8333e87c3e875e4895f8b64df758198deafc --chmod=a+rX https://raw.githubusercontent.com/docker-library/postgres/4f9ced003ba58a854656ba150d146243d27ae3ac/LICENSE /licenses/docker-library-postgres/LICENSE
ADD --checksum=sha256:372996c5080b9f7f74c6c4b888af414fd3eb392264b4e8a96bd519d953657598 --chmod=a+rX https://raw.githubusercontent.com/debuerreotype/debuerreotype/308cd89b8f84045d51f7e7f78d9e7ee98c1ab92a/LICENSE /licenses/debuerreotype/LICENSE

# pgBackRest comes from the PostgreSQL Global Development Group's repository, which the official
# image already trusts, at an exact version. ca-certificates holds the certificate authorities that
# a bucket's certificate is checked against, unless the deployment names an authority of its own
# (OPS-17); the official image has none. jq reads pgBackRest's info for the retention that keeps the
# backups restores started from (retention.jq). zlib1g comes from Debian's security updates at
# 1.3.1-1+deb13u1, which fixes CVE-2026-76844 and CVE-2026-85091, rated high, in the 1.3.1-1+b1 that
# the official image's build holds (OPS-13). The C library's four packages come from Debian's
# security updates at 2.41-12+deb13u6, which fixes CVE-2026-5435, CVE-2026-19499, CVE-2026-84243 and
# CVE-2026-136270, rated high, in the 2.41-12+deb13u4 that the build holds. The four packages of the
# Kerberos libraries, which the server and psql load, come from Debian's security updates at
# 1.21.3-5+deb13u2, which fixes CVE-2026-112314, CVE-2026-112320 to CVE-2026-112323 and
# CVE-2026-119079, rated high, in the 1.21.3-5+deb13u1 that the build holds. OpenSSL's three
# packages, whose library the server and psql load, come from Debian's security updates at
# 3.5.10-1~deb13u1, which fixes CVE-2026-84786, CVE-2026-88823, CVE-2026-95691, CVE-2026-95692,
# CVE-2026-107493, CVE-2026-107494, CVE-2026-107496, CVE-2026-121482 and CVE-2026-124709, rated
# high, in the 3.5.7-1~deb13u3 that the build holds. The two packages of shadow, passwd and
# login.defs, come from Debian's security updates at 1:4.17.5-0+deb13u1, which fixes
# CVE-2026-150246, rated high, in the 1:4.17.4-2 that the build holds. The build fails once the
# official image holds one of the five fixes, so each leaves the install with the update of the
# digest that brings it.
RUN if dpkg --compare-versions "$(dpkg-query --show --showformat='${Version}' zlib1g)" ge 1:1.3.dfsg+really1.3.1-1+deb13u1; then \
        echo "postgres:18.6 holds zlib1g 1.3.1-1+deb13u1 or later: remove it from this install" >&2; exit 1; \
    fi \
    && if dpkg --compare-versions "$(dpkg-query --show --showformat='${Version}' libc6)" ge 2.41-12+deb13u6; then \
        echo "postgres:18.6 holds libc6 2.41-12+deb13u6 or later: remove the C library's packages from this install" >&2; exit 1; \
    fi \
    && if dpkg --compare-versions "$(dpkg-query --show --showformat='${Version}' libkrb5-3)" ge 1.21.3-5+deb13u2; then \
        echo "postgres:18.6 holds libkrb5-3 1.21.3-5+deb13u2 or later: remove the Kerberos libraries' packages from this install" >&2; exit 1; \
    fi \
    && if dpkg --compare-versions "$(dpkg-query --show --showformat='${Version}' libssl3t64)" ge 3.5.10-1~deb13u1; then \
        echo "postgres:18.6 holds libssl3t64 3.5.10-1~deb13u1 or later: remove OpenSSL's packages from this install" >&2; exit 1; \
    fi \
    && if dpkg --compare-versions "$(dpkg-query --show --showformat='${Version}' passwd)" ge 1:4.17.5-0+deb13u1; then \
        echo "postgres:18.6 holds passwd 1:4.17.5-0+deb13u1 or later: remove shadow's packages from this install" >&2; exit 1; \
    fi \
    && apt-get update \
    && apt-get install --yes --no-install-recommends pgbackrest=2.59.3-1.pgdg13+1 ca-certificates=20250419+deb13u1 jq=1.7.1-6+deb13u4 zlib1g=1:1.3.dfsg+really1.3.1-1+deb13u1 \
        libc6=2.41-12+deb13u6 libc-bin=2.41-12+deb13u6 libc-l10n=2.41-12+deb13u6 locales=2.41-12+deb13u6 \
        libkrb5-3=1.21.3-5+deb13u2 libgssapi-krb5-2=1.21.3-5+deb13u2 libk5crypto3=1.21.3-5+deb13u2 libkrb5support0=1.21.3-5+deb13u2 \
        libssl3t64=3.5.10-1~deb13u1 openssl=3.5.10-1~deb13u1 openssl-provider-legacy=3.5.10-1~deb13u1 \
        passwd=1:4.17.5-0+deb13u1 login.defs=1:4.17.5-0+deb13u1 \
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
