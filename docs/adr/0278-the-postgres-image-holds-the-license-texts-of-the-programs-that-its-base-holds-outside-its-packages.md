# ADR-0278: The Postgres image holds the license texts of the programs that its base holds outside its packages

## Context

ADR-0277 gave the API's image the license texts of what its binary is built from, and left the Postgres image as it was, with what the official image holds. This decision changes that one point: the rest of ADR-0277 stands.

The reference deployment's Postgres image starts from the official image, `postgres:18.6`, pinned by digest. What was measured, in the layout that `just image` wrote from the repository's `deploy/postgres/Dockerfile`, on 2026-12-06, is a reading of the files and the licenses, and no legal advice:

- Of the image's 151 installed packages, 148 hold their copyright file under `/usr/share/doc/`, and the other three link there to the directory of a package that does.
- The official image's own layers leave 106 regular files that no list of a package's files names, but dpkg's own records under `/var/lib/dpkg/`, on each platform. Four of them are programs, files with an execute bit:
  - `/usr/local/bin/gosu`, which the official image's build downloads from gosu's releases, as a binary alone, 1,769,900 bytes for linux/amd64 and 1,830,424 for linux/arm64. Both record, in their build information, Go 1.24.6 and the modules `github.com/tianon/gosu` v1.19.0, `github.com/moby/sys/user` v0.1.0 and `golang.org/x/sys` v0.1.0. The archives of the last two on the Go module proxy hash to the sums that the binary records.
  - `docker-entrypoint.sh` and `docker-ensure-initdb.sh` in `/usr/local/bin`, the official image's entry point, the same bytes as those of `docker-library/postgres` at its commit `4f9ced00`, the repository that the official image is built from.
  - `/usr/sbin/policy-rc.d`, of 255 bytes, which debuerreotype, the tool that builds Debian's image, writes as it writes its configuration files. The history of the image's first layer names debuerreotype 0.17.
- The other 102 are no programs: configuration, records and data that the packages' scripts, the system's tools and debuerreotype write, such as `/etc/passwd`, the logs under `/var/log/`, the locales that `locale-gen` compiled from the package `locales`, and debuerreotype's settings of apt under `/etc/apt/apt.conf.d/`; packages' files and copies of them; the public key of the PostgreSQL Global Development Group's repository; and a certificate, with its key, that the package `ssl-cert` made as the image was built. Of the packages' files and their copies, `/root/.bashrc` is `base-files`'s `dot.bashrc`, and the package `postgresql-18`'s `postgresql.conf.sample` stands where `dpkg-divert` moved it, as `/usr/share/postgresql/postgresql.conf.sample.dpkg`, beside a copy in which the official image sets `listen_addresses = '*'`.
- The licenses, as each source's repository holds its `LICENSE` file at the root, at the commit of the version that the image holds: gosu's and `moby/sys`'s are Apache-2.0, Go's and `golang.org/x/sys`'s BSD-3-Clause, `docker-library/postgres`'s and debuerreotype's MIT. None of those six roots holds a `NOTICE` file. The `LICENSE` files that the two modules' archives hold are the same bytes as their repositories'. Go's license asks that "Redistributions in binary form must reproduce the above copyright notice, this list of conditions and the following disclaimer in the documentation and/or other materials provided with the distribution", and MIT's that its notice be "included in all copies or substantial portions of the Software".
- The image held none of those texts: no path of it but `/usr/local/bin/gosu` holds `gosu`, and none holds `golang`, `debuerreotype` or `docker-library`.

The alternatives were:

- **The texts in the repository**, which the Dockerfile copies, as it copies the licenses beside the data in `crates/app/data/` for the API's image. Each text would be copied by hand, and where it came from would stand only in a commit message. A download pinned by its checksum names its source, at its commit, in the Dockerfile, and fails the build if the bytes differ.
- **The texts that the build finds for itself**: a stage of Go's image that reads the modules that gosu records with `go version -m`, and fetches their archives with `go mod download`. A base that brings another gosu would need no hand step. The build would then hold a toolchain of Go, reach the module proxy and its checksum database whenever its cache misses, and need a toolchain of the version that gosu records for the license of Go itself; the proxy has no archive of the version that gosu records for itself, v1.19.0. The end-to-end test fails on a gosu that records other modules than those whose texts the image holds, which the hand step then settles.
- **The texts of every file outside the packages**, not of the programs alone. The 102 other files are configuration, records, data, packages' files and copies of them, a public key and a certificate made for the image. A check of all of them would hold a list of files that the packages' scripts write, which changes with those packages. debuerreotype's license, which the image now holds for `policy-rc.d`, covers the files that it writes beside it.
- **gosu removed** by a later layer. The official image's layer still holds it, and a pull of the image takes each layer.
- **A directory under `/usr/share/doc/`**, beside the packages' copyright files. That directory is the Debian packages', as ADR-0277 found for the API's image, and `/licenses` is the same place in both images.

## Decision

The Postgres image holds, in `/licenses`, the license texts of each program of other makers' that the official image holds outside its Debian packages, as OPS-24 lists them: for gosu, the license of each module and of the Go distribution of the version that it records, under the module's path and version or under that version; for the entry point's scripts, the license of the official image's repository; and for `policy-rc.d`, debuerreotype's. Each is the `LICENSE` file at the root of its source's repository, at the commit of the version that the image holds, with any `NOTICE` file there, which the Dockerfile downloads, pinned by its checksum. `--chmod=a+rX` gives each file the mode 0644, and each directory that a download creates 0755: `--chmod=0644` gave those directories 0644 too, which only root may enter.

The end-to-end test of OPS-24 lists the programs of the image that no package names, but the repository's own, and fails unless they are the four that the rule names. It reads gosu's build information, and fails unless `/licenses` holds a text for each module and for the version of Go that it records, and unless each file of `/licenses` stands in a directory that the rule names.

The owner decided on 2026-12-06 that the Postgres image holds the license texts of what its base holds outside its packages (#89). The files, their place, their sources and the test were decided as the developer's choice within it, and so was the reach of OPS-24, the programs: the other files that the base holds outside its packages are those that the Context describes, the packages' files and their copies under the licenses whose texts the packages' copyright files hold, and debuerreotype's under the license that the image now holds for `policy-rc.d`.

## Consequences

- A base whose gosu records other modules, other versions of them, or another version of Go fails the end-to-end test until the Dockerfile downloads their texts. Dependabot's update of the base's digest runs that test.
- A base that brings another program outside its packages fails the same test until OPS-24 and the test name it, and the Dockerfile downloads its license.
- The six downloads are pins that are updated by hand, with the versions of the packages that the Dockerfile installs ([CI](../operations/ci.md#dependency-updates)).
- An image's build reaches `raw.githubusercontent.com` for the six downloads.
- The image grows by the six texts, 27,804 bytes, in six layers.
- The software bill of materials (SBOM) goes on listing what gosu records, which Grype reads: it declares BSD-3-Clause for Go's standard library, and no license for the three modules, and holds no text.
- The images of other makers that the reference deployment runs, such as Caddy's and Grafana's, which the template doesn't publish, stay as they are.

## Status

Accepted.
