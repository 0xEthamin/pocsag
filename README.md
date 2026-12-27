# DAB+ / POCSAG compatibility

Does a DAB+ transmitter in block 5A (174.928 MHz) disturb POCSAG paging
receivers at 173.925 MHz, and why? This tool studies three mechanisms:
unwanted emissions of the transmitter, selectivity of the receiver, and
blocking.

School project, EMC course, ISEP.

The page computes in the browser. It shows each term of the link budget, the
protection distances with their validity flags, the plots and the exclusion map
of Metz, and compares up to three studies. It loads and saves scenarios as
[TOML files](scenarios).

## Run

With Docker, then open <http://localhost:8080>:

```sh
docker build -t pocsag .
docker run --rm -p 8080:8080 pocsag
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
