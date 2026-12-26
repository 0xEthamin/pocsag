# check=skip=FromPlatformFlagConstDisallowed
# The build stage runs on x86-64. Its output is static, so the final image can
# target any platform.
FROM --platform=linux/amd64 rust:1.100.1-slim AS build
ARG TRUNK=0.21.14
ARG TRUNK_SHA256=f2b4680cd239693a646a2795e4633c625328d7b2a044fbe749fa3a2fe9e7036b
ADD https://github.com/trunk-rs/trunk/releases/download/v${TRUNK}/trunk-x86_64-unknown-linux-gnu.tar.gz /tmp/trunk.tar.gz
RUN echo "${TRUNK_SHA256}  /tmp/trunk.tar.gz" | sha256sum --check \
    && tar --extract --gzip --file /tmp/trunk.tar.gz --directory /usr/local/bin
WORKDIR /src
COPY . .
# The caches keep the compiled dependencies between two builds.
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    --mount=type=cache,target=/root/.cache/trunk \
    cd crates/web && trunk build --release --locked

# One static binary on an empty image: no shell, no package.
FROM joseluisq/static-web-server:2
COPY deploy/server.toml /server.toml
COPY --from=build /src/crates/web/dist /public
ENV SERVER_CONFIG_FILE=/server.toml
USER 65532:65532
EXPOSE 8080
