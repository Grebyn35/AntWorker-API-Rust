# ADR-0277: The image holds the license texts of what its binary is built from

## Context

CODE-13 settles which licenses a dependency may come in under. Nothing settled what goes out with the image, whose binary is compiled from those dependencies. Most of the licenses that CODE-13 allows ask something of a copy that is passed on in compiled form. This is a reading of their texts, and no legal advice:

- MIT: "The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software."
- Apache-2.0: "You must give any other recipients of the Work or Derivative Works a copy of this License", and, where the work includes a `NOTICE` text file, "a readable copy of the attribution notices contained within" it.
- BSD-3-Clause: "Redistributions in binary form must reproduce the above copyright notice, this list of conditions and the following disclaimer in the documentation and/or other materials provided with the distribution."

What the repository held was measured on 2026-12-05:

- Of the 374 packages in `Cargo.lock`, the binary's build compiles 255 crates from the registry, as its normal and its build dependencies, the same ones for both of the image's targets. 43 name MIT as their only license, and 10 Apache-2.0. None packages a `NOTICE` file.
- The image of 0.1.0-rc.12 added one file to its base, the binary, in which no license text stands. Its base keeps the copyright file of each of its own six packages.
- The image's software bill of materials (SBOM) named 239 crates, each with its license and its copyright as `NOASSERTION`. Six of them no build compiles: `sqlx-mysql` and `sqlx-sqlite`, which are optional dependencies of sqlx that `Cargo.lock` holds, and the four that they alone bring. `cargo metadata` gives the two as dependencies of sqlx, which is what cargo-auditable records in the binary, and `cargo tree` gives nothing that depends on them.
- The binary also holds what no list of crates names. Rust's standard library is compiled in, and the pinned toolchain holds a file, `COPYRIGHT-library.html`, that states the library's copyrights and licenses, and those of the crates it is built with. zig links the binary: for a link of a small program with the image's tools, it built a C library, its compiler runtime and an unwinder for each target, and the binary came out the same, byte for byte, with the toolchain's own copies of the C library and the unwinder moved away. The code also includes one file of another maker's, the list of breached passwords that AUTH-003 names: SecLists', under MIT, whose notice stood beside it in the repository.
- What the Postgres image's Dockerfile adds of other makers' comes as Debian packages: of the image's 151 installed packages, 148 hold their copyright file under `/usr/share/doc/`, and the other three link there to the directory of a package that does. The official image that it starts from holds files outside its packages, among them `gosu`, a program compiled from Go, and no other file of the image has that name in its own.
- The registry refuses a pull of either image to a caller who isn't signed in, so the images reached the owner's account and those it gives access. A copy is passed on once the packages are made public, or a product made from the template publishes its image or hands it to a customer.

The alternatives were:

- **A document that tells a product to add the texts** before it passes its image on. Each product would then do the work, and find out how, and the template's own image would stay without them.
- **The texts beside the image**, as an attestation, like the SBOM. An attestation is a manifest of the image's index, beside each platform's image, and no part of that image: a copy that is pulled, or passed on, by the platform's own digest holds none.
- **cargo-bundle-licenses** for the crates' texts. Its README gives its use as a file kept in the repository, which a developer completes by hand where the tool finds no text, and which CI compares with a new one: each change of `Cargo.lock`, as Dependabot proposes each week, would change that file. cargo-about, from the makers of cargo-deny, writes its output as the image is built, from the same license expressions that cargo-deny reads.
- **MIT first** among a crate's choices. For a crate in whose package it finds no text of the license, cargo-about gives the license's standard text. MIT's reads `Copyright (c) <year> <copyright holders>`, which is no crate's notice: with MIT first, three crates of the binary got it. Apache-2.0's terms ask a copy for the license itself, and for no line of an author's outside a `NOTICE` file. With Apache-2.0 first, the 40 crates in whose packages cargo-about found no text were each taken under Apache-2.0.
- **A directory under `/usr/share/doc/`**, where the base keeps its packages' copyright files. That directory is the Debian packages', which the binary isn't, and `/licenses` at the root is found without knowing the binary's name.
- **Every license text of the toolchain's `licenses` directory.** It holds twelve, and the library's file names five of them for the library's own files: `/licenses` would then show licenses, such as `GPL-3.0-or-later.txt`, that the file puts nothing of the library under.
- **The texts compiled into the binary**, with a subcommand that prints them. A file in the image meets what the licenses ask, and a subcommand is an addition that a later decision can make.

## Decision

The API's image holds, in `/licenses`, the license texts of what its binary is built from, as OPS-23 lists them: the crates', which cargo-about writes into `crates.txt` through `about.hbs`, with each `NOTICE` file of a crate's package; the standard library's, as the pinned toolchain holds them; those of what zig links in, as the pinned zig's archive holds them; and the license of each file of another maker's that the code includes, which stands beside the file in `crates/app/data/`. The image's build puts them into one layer, which both platforms' images share: it writes the crates' from the manifests and the lock that it compiles the dependencies from, and copies the others.

`about.toml` lists the licenses that `deny.toml` allows, Apache-2.0 first, so a crate that offers it is taken under it. A standard text stands for Apache-2.0 alone: the end-to-end test of OPS-23 fails on one of another license, until a `clarify` table of `about.toml` names the file that holds the crate's own text. The same test compares `crates.txt` with the crates that `cargo tree` lists as normal and build dependencies of `app` for the image's targets, and reads which licenses the standard library's file names for the library's own files. It doesn't compare with the SBOM, which lists crates that no build compiles.

The owner decided on 2026-12-05 that the template guarantees the texts in its published image. The files, their place, the tool and the test were decided as the developer's choice within it.

## Consequences

- A crate that a product adds brings its license text into the next image that is built. The image's build fails on a crate whose license `about.toml`'s list doesn't satisfy, and the end-to-end tests fail while that list and `deny.toml`'s hold different licenses, so a license that joins CODE-13's list joins both.
- A crate under a license other than Apache-2.0 in whose package cargo-about finds no text of it fails the end-to-end test, until `about.toml` holds a `clarify` table for it. One whose table names a file of the crate's repository has cargo-about fetch that file as the image is built.
- A file of another maker's that a product has its code include goes into `crates/app/data/`, with its license beside it.
- The image grows by its `/licenses`, 1,990,324 bytes when this was decided, of which the standard library's file is 1,512,515.
- An update of the toolchain or of zig brings the files of the new one. The end-to-end test fails when the standard library's file names a license for the library's own files whose text the build doesn't copy.
- The SBOM goes on naming no license, and on listing the six crates that no build compiles: its generator reads what the binary records.
- The Postgres image, with what the official image holds, and the images of other makers that the reference deployment runs, stay as they are.
- `/licenses` holds no text for the template's own code, which has no license (ADR-0265).

## Status

Accepted.
