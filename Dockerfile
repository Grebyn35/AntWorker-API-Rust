# syntax=docker/dockerfile:1.27.1@sha256:4edf897a3ffa55b89f906fc8cc78afdb3f1834cc9c7083565e611a8a7d5fe99e

# The API's image (OPS-13). `just image` builds it for linux/amd64 and linux/arm64 (OPS-12):
# the binary for both is compiled once, on the platform of the machine that builds, and each
# platform's image copies its own. docs/operations/release.md describes the image.

# zig is the C compiler and the linker for both targets, for the C and assembly in ring.
FROM --platform=$BUILDPLATFORM alpine:3.24.4@sha256:f59abe656b692d901e184be3445e084786602108599d2a51d229c0f5a48c71bf AS zig-amd64
ADD --checksum=sha256:70e49664a74374b48b51e6f3fdfbf437f6395d42509050588bd49abe52ba3d00 https://ziglang.org/download/0.16.0/zig-x86_64-linux-0.16.0.tar.xz /zig.tar.xz
RUN mkdir /zig && tar -xJf /zig.tar.xz -C /zig --strip-components=1

FROM --platform=$BUILDPLATFORM alpine:3.24.4@sha256:f59abe656b692d901e184be3445e084786602108599d2a51d229c0f5a48c71bf AS zig-arm64
ADD --checksum=sha256:ea4b09bfb22ec6f6c6ceac57ab63efb6b46e17ab08d21f69f3a48b38e1534f17 https://ziglang.org/download/0.16.0/zig-aarch64-linux-0.16.0.tar.xz /zig.tar.xz
RUN mkdir /zig && tar -xJf /zig.tar.xz -C /zig --strip-components=1

FROM zig-$BUILDARCH AS zig

# rustup installs the toolchain that rust-toolchain.toml pins, whichever one the image holds
# (CODE-01). cargo-zigbuild builds with zig, cargo-auditable records the crates in the binary for
# the scans and the software bill of materials (SBOM), cargo-chef builds the dependencies in a
# layer of their own, which a change to the API's own code leaves cached, and cargo-about writes
# the crates' license texts (OPS-23).
FROM --platform=$BUILDPLATFORM rust:1.100.0-slim-trixie@sha256:6f14b2b4b278ec0d50aa1d69541c304ce0f95e0f6268487aa9924af1c2e9aebe AS tools
COPY --from=zig /zig /opt/zig
ENV PATH=/opt/zig:$PATH
WORKDIR /src
COPY rust-toolchain.toml .
RUN rustup toolchain install && rustup target add x86_64-unknown-linux-musl aarch64-unknown-linux-musl
RUN cargo install --locked cargo-zigbuild@0.24.0 cargo-auditable@0.7.7 cargo-chef@0.1.78
RUN cargo install --locked --features=cli cargo-about@0.9.3

FROM tools AS planner
COPY . .
RUN cargo chef prepare --recipe-path recipe.json

# Static binaries against musl, so the image needs no C library.
FROM tools AS build
ENV SQLX_OFFLINE=true
COPY --from=planner /src/recipe.json recipe.json
RUN cargo chef cook --release --locked --zigbuild --target x86_64-unknown-linux-musl --target aarch64-unknown-linux-musl --package app --bin antworker-api --recipe-path recipe.json
# The license texts of what the binary is built from (OPS-23). The crates' come by the manifests
# and the lock that cargo-chef left here, so a change to the API's own code leaves this layer
# cached too: cargo-about writes their texts, and the loop copies the NOTICE files of their
# packages. The others are copies too: of the licenses beside the data that the code includes,
# and of files of the toolchain and of zig.
COPY about.toml about.hbs ./
COPY crates/app/data/*.LICENSE /out/licenses/data/
RUN mkdir -p /out/licenses/rust /out/licenses/zig \
    && chmod 0644 /out/licenses/data/*.LICENSE \
    && cargo about generate --locked --fail --config about.toml --manifest-path crates/app/Cargo.toml --output-file /out/licenses/crates.txt about.hbs \
    && cargo tree --locked --package app --edges normal,build --target x86_64-unknown-linux-musl --target aarch64-unknown-linux-musl --prefix none --format '{p}' > /tmp/crates \
    && sed -n 's/^\([^ ]*\) v\([^ ]*\).*$/\1-\2/p' /tmp/crates | sort -u | while read -r package; do \
        for notice in /usr/local/cargo/registry/src/*/"$package"/[Nn][Oo][Tt][Ii][Cc][Ee]*; do \
            if [ -f "$notice" ]; then mkdir -p "/out/licenses/crates/$package" && cp "$notice" "/out/licenses/crates/$package/" || exit 1; fi; \
        done; \
    done \
    && cd "$(rustc --print sysroot)/share/doc/rust" \
    && cp --parents COPYRIGHT-library.html licenses/Apache-2.0.txt licenses/MIT.txt licenses/Unicode-3.0.txt licenses/LLVM-exception.txt licenses/BSD-2-Clause.txt /out/licenses/rust/ \
    && cd /opt/zig \
    && cp --parents LICENSE lib/libc/musl/COPYRIGHT lib/libunwind/LICENSE.TXT /out/licenses/zig/
COPY . .
RUN cargo auditable zigbuild --release --locked --package app --bin antworker-api --target x86_64-unknown-linux-musl --target aarch64-unknown-linux-musl \
    && mkdir -p /out/amd64 /out/arm64 \
    && cp target/x86_64-unknown-linux-musl/release/antworker-api /out/amd64/ \
    && cp target/aarch64-unknown-linux-musl/release/antworker-api /out/arm64/

# distroless's static base holds the operating system's certificate store (ADR-0038), time zone data
# and the unprivileged user 65532, and no shell or package manager.
FROM gcr.io/distroless/static-debian13:nonroot@sha256:aafe993665bf6200db38a02c11a9351e782a84b6a45e7f33b6695638c88e3931
ARG TARGETARCH
COPY --from=build /out/licenses /licenses
COPY --from=build /out/$TARGETARCH/antworker-api /usr/local/bin/antworker-api
USER 65532:65532
# health waits up to 3 seconds for the connection, and up to 3 for each read of the answer
# (PLATFORM-063); a check that runs past its 5-second timeout fails. A one-shot subcommand, such
# as migrate, serves nothing, so its checks fail; the start period keeps a short run from being
# marked unhealthy.
HEALTHCHECK --interval=10s --timeout=5s --start-period=60s --start-interval=1s --retries=3 \
    CMD ["/usr/local/bin/antworker-api", "health"]
ENTRYPOINT ["/usr/local/bin/antworker-api"]
CMD ["serve"]
