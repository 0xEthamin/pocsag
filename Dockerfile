# check=skip=FromPlatformFlagConstDisallowed
# The build stage runs on x86-64. Its output is static, so the final image can
# target any platform.
FROM --platform=linux/amd64 rust:1.100.1-slim@sha256:ad7ede69a91f2774ba938f9beeb7971568f056854f269b7be7b27cfb4d72062e AS build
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
FROM joseluisq/static-web-server:2.44.4@sha256:9816c7236b4ff2b591f0866870943efd56887803bf6fd4e7d7195790933b58d9
COPY deploy/server.toml /server.toml
COPY --from=build /src/crates/web/dist /public
ENV SERVER_CONFIG_FILE=/server.toml
USER 65532:65532
# An unprivileged user opens port 80 only if the container has
# net.ipv4.ip_unprivileged_port_start <= 80, the default of Docker.
EXPOSE 80
