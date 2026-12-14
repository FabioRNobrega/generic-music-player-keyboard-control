# Build-only container: compiles a static Linux binary and exports it.
# The tool itself always runs on the host, never in this container.
ARG RUST_IMAGE=docker.io/library/rust:1.100.1-alpine3.25
FROM ${RUST_IMAGE} AS build
RUN apk add --no-cache musl-dev
WORKDIR /src
COPY . .
RUN cargo build --release --locked --target x86_64-unknown-linux-musl

FROM scratch AS export
COPY --from=build /src/target/x86_64-unknown-linux-musl/release/global-media-shortcuts /global-media-shortcuts
