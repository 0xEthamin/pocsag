# DAB+ / POCSAG compatibility

Does a DAB+ transmitter in block 5A (174.928 MHz) disturb POCSAG paging
receivers at 173.925 MHz, and why? This tool studies three mechanisms:
unwanted emissions of the transmitter, selectivity of the receiver, and
blocking.

School project, EMC course, ISEP.

The page computes in the browser. The settings are on the left, the results on the
right: protection distance, area at risk on the map of Metz, plots and link budget.
The top bar shows three scenarios of the report and the one of the user. The page
compares two scenarios side by side, and loads and saves them as
[TOML files](scenarios).

## Run

With Docker, then open <http://localhost:8080>:

```sh
docker build -t pocsag .
docker run --rm -p 8080:80 pocsag
```

For development, with [Trunk](https://trunkrs.dev):

```sh
cd crates/web && trunk serve
```

To write the tables and figures of the report in an existing directory outside
this repository:

```sh
cargo run -p export -- REPORT_DIR
```

Rust and its targets install from `rust-toolchain.toml`. The tests also need
`python3`.

## Deploy

CI publishes the image for x86-64 Linux as `ghcr.io/0xethamin/pocsag`:

| Tag | Content |
|---|---|
| `latest`, `1.1.0` | A release |
| `main` | Last commit of `main` that passed every check |
| `sha-1a2b3c4` | One commit |

[`compose.yaml`](https://github.com/0xEthamin/pocsag/blob/main/compose.yaml) is
a minimal example: read-only container, no capability, restart after a failure.

```sh
docker compose up -d
```

The container speaks plain HTTP on its port 80 and does no redirection. A
reverse proxy such as Traefik sits in front of it and handles TLS. A proxy that
runs in a container shares a network with this one and reaches port 80 directly,
so the `ports` entry can go.

The server runs as user 65532, without root. Linux lets it open port 80 only if
`net.ipv4.ip_unprivileged_port_start` is 80 or less inside the container. Docker
sets it to 0 by default and `compose.yaml` states it. The container stops with
`Permission denied` when the value is 1024, the usual case with
`--network host`.

## Releases

A tag `v*` creates a [GitHub release](https://github.com/0xEthamin/pocsag/releases)
with `pocsag-VERSION.zip`, the complete software deliverable: the built page, the
Docker image for offline use, the documentation, the code documentation, the
coverage report, the scenarios and the source code. Its `INDEX.md` describes
each part. To check that this repository built an image:

```sh
gh attestation verify oci://ghcr.io/0xethamin/pocsag:latest --repo 0xEthamin/pocsag
```

## Documentation

- [Physical model](docs/MODEL.md)
- [Assumptions and sources](docs/ASSUMPTIONS.md)
- [Verification](docs/VERIFICATION.md)
- [Architecture, tests and gates](docs/ARCHITECTURE.md)

## License

[MIT](LICENSE) for the code. The material below keeps its own terms.

## Third-party material

- Map backgrounds: Plan IGN and BD ORTHO, (c) IGN, Licence Ouverte 2.0.
- Site positions: (c) OpenStreetMap contributors, ODbL.
- [Leaflet](https://leafletjs.com), BSD-2-Clause.
- [Arimo](https://github.com/googlefonts/arimo), SIL Open Font License 1.1.
