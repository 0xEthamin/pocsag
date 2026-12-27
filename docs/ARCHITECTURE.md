# Architecture

## Overview

A static web page computes everything in the browser. A command-line exporter
runs the same Rust code to produce the data and figures of the report.

| Crate | Role | Depends on | Rigour |
|---|---|---|---|
| `crates/physics` | Pure computation: units, mask, receiver, propagation, criteria, solver, grid | nothing | strict |
| `crates/scenarios` | Studies of the report, TOML scenario files: parsing and validation | `physics`, `serde`, `toml` | strict |
| `crates/figures` | SVG figures and CSV tables, returned as text, and exclusion areas | `physics` | relaxed |
| `crates/export` | Writes the output of `figures` to disk | all of the above | relaxed |
| `crates/web` | User interface | all but `export`, `leptos` | relaxed |
| `xtask` | Style gate | nothing | relaxed |

A manifest names an internal dependency when the code uses it, because cargo
warns about unused ones.

Strict means 100 % line coverage and no surviving mutant.

## Decisions

### Page: settings on the left, results on the right

- The page is a tool that fills the screen. A change of a setting updates the key
  figures and the view beside it. Narrow screens stack the results over the
  settings.
- A scenario is one set of parameters. The top bar shows three base scenarios of
  the report and the user scenario. A change of a base scenario goes to a copy,
  the user scenario, and an undo brings back the one it replaces.
- Views: map, spectrum, levels, C/I or I/N, link budget, comparison. The
  comparison shows two scenarios at one scale with their differences, computed
  before rounding.
- The user drags the points of the mask, of the selectivity curve and of the
  antenna pattern, or types their values. A drag moves a draft, and the
  calculation runs when the point drops.
- Help is in the "?" bubbles. The assumptions, validity flags, sources and
  licences are on the Notes page. The validity flags also show under the key
  figures.
- A distance and an area do not share a geometry: the distance is on the line of
  the two sites, the area is on the map with the antenna pattern. The page gives
  the cause of each, which can differ.
- "Coverage edge" replaces the wanted signal computed for Metz by the level at the
  edge of coverage. The key figures and the map change together, under a warning.
- Blue is blocking, red is interference, alone or with blocking. The figures of
  the report keep blue and orange.

### Rendering: client side (CSR)

leptos runs in the browser and the server sends static files.

- Server rendering with hydration, or islands: both need a Rust server, a
  second build of the application and `cargo-leptos`. The page has no private
  data, no database and no need for search indexing.
- Cost of CSR: the page stays empty until the WebAssembly file loads.

### Build: Trunk

Trunk compiles the page and downloads the matching `wasm-bindgen`. Links are
relative, so the page works at any path of a host.

### Hosting: Docker

`Dockerfile` builds the page and serves it with
[static-web-server](https://static-web-server.net), without root, on port 80.
The final image holds one static binary and the page: no shell and no system
package to patch. The container speaks plain HTTP: the reverse proxy of the host
handles TLS. The same image runs on a laptop for an offline demonstration.

User 65532 can open port 80 because Docker sets
`net.ipv4.ip_unprivileged_port_start` to 0 in the network of a container. The
server needs no capability. It does not start on the network of the host, where
the value is usually 1024. `compose.yaml` shows the intended restrictions. CI
builds the image for x86-64 only, the platform of the server.

The binary does not list its crates, so an image scanner cannot see their
flaws. Scan the `Cargo.lock` of the static-web-server release instead.
The `Dockerfile` pins both base images by digest, so an update of
static-web-server is a change of its version and digest.

### Publication: GitHub Container Registry and releases

The workflow `ci.yml` builds the image once and passes it from job to job as a
file, so the published image is the tested one.

| Job | Runs on | Right to write |
|---|---|---|
| `lint`, `test`, `deny`, `image` | `main`, tags `v*`, pull requests | none |
| `publish` | `main` and tags `v*`, after the four jobs above | packages, attestations |
| `bundle` | tags `v*` | none |
| `release` | tags `v*` | contents |

- `publish` and `release` hold a token that can write. They check out no code
  and run no build.
- `publish` pushes the tags `sha-<commit>` and `main`, or for a tag `v*`
  `sha-<commit>`, `<version>` and `latest`. The tag must match the version in
  `Cargo.toml`, without a pre-release suffix. A tag builds its own image, and `sha-<commit>` moves to it.
- `tools/release/smoke.sh` tests the image with the restrictions of
  `compose.yaml`. `tools/release/bundle.sh` assembles the archive of the
  release, and takes its page out of the image. Both also run on a laptop.
- GitHub signs the provenance of the image and an SBOM. The SBOM lists the
  crates of `Cargo.lock`. It covers neither static-web-server, identified by its
  version and digest in the `Dockerfile`, nor Leaflet.
- Actions are pinned by commit. No job uses a build cache, because a cache could
  carry a file from another run into a release.

### Plots: SVG written in Rust

`figures` returns SVG text. The page inserts it and the exporter saves it, so
the report shows the curves of the tool. A JavaScript library would need a
second implementation for the report. A figure of the report states its
assumptions and, in a separate block, the validity flags of the model.
`figures::Style` chooses between this document and the drawing alone, in the
colours of the page and at the full or half width of the screen.

`rsvg-convert` converts the files for LaTeX. It stores the background of a map
without compression (21 MB), which Ghostscript reduces to 2 MB:

```sh
cd REPORT_DIR/figures
for f in *.svg; do
  rsvg-convert -f pdf "$f" | gs -q -dNOPAUSE -dBATCH -sDEVICE=pdfwrite \
    -dDownsampleColorImages=false -dAutoFilterColorImages=false \
    -dColorImageFilter=/DCTEncode -sOutputFile="${f%.svg}.pdf" -
done
```

### Exclusion map: Leaflet over IGN backgrounds

- `crates/web/assets/site-map.js` wraps Leaflet in a `<site-map>` element. The
  Rust code sets its attributes and listens to its `change` event, and calls no
  JavaScript.
- Two images of Metz (map and aerial view, about 14 km by 9 km) are part of the
  page and need no network. IGN tiles cover them when the browser is online.
- The page shows the excluded area on the Leaflet map, by criterion that fails.
  `ExclusionMap::overlay` in `figures` draws it as SVG with the corners that it
  covers, and Leaflet stretches it over them. The map of the report comes from
  `ExclusionMap::draw`, with the same cells and contours. The sites must lie
  inside the image.
- If the image cuts the area, `ExclusionMap::widened` computes it again on a
  square around the DAB+ transmitter, 20 to 320 km wide. The cells then measure
  50 to 800 m instead of 25 m. On circles of known radius the area is within 0.5 %.
  Offline, the background stops at the image. The report does not use these
  squares.
- The view opens on both sites and stays the same for every area that it holds,
  so two studies compare at one scale. For a larger area it zooms out by steps.
  Compare gives both maps the larger view.
- The user drags a site or types its position. The distance between the sites,
  which the curves use, then follows. The report scenarios keep 4.2 km.
- `tools/basemap/fetch.py` downloads the images again. Changing their corners
  requires the same change in `site-map.js` and in `crates/figures/src/map.rs`.
- Leaflet 1.9.4 is copied in `crates/web/vendor/leaflet`, with its licence.

### Font: Arimo, vendored

`crates/web/vendor/arimo` holds one variable font file (Latin, 20 KB) with its
licence, so the page looks the same offline.

### Scenario files: TOML in the units of the page

- A file holds a title and one to three studies, with the units in the names of
  the fields. `scenarios/` holds the three scenarios of the report, and the page
  embeds them. A test compares them with the studies that the exporter computes.
- `scenarios::input` validates a file and the forms with the same code. An error
  names its field. `physics` receives no input before this validation.
- A file has at most 64 KiB, and a curve at most 32 points. The page checks the
  size of a file before it reads it. An unknown field is an error.
- The page hides the results while an input is invalid, so a number on the
  screen always matches the fields. It names the field and opens its group.
- `figures` escapes the names and titles, which reach the page inside SVG text.

### Exporter

    cargo run -p export -- REPORT_DIR

Tables go to `REPORT_DIR/data/tool` and figures to `REPORT_DIR/figures`. The
oracle owns the files directly under `REPORT_DIR/data`, so the tool never
overwrites the values that check it. The exporter refuses a directory inside the
repository and an output that is a symbolic link. The maps refer to `plan.jpg`, which it copies next to them.

## Rules of the computation core

- Inputs and outputs follow `MODEL.md`. A result carries each term of the link
  budget, not only the total.
- Powers (dBm), gains and ratios (dB) have distinct types. Power sums go
  through linear units in one function.
- Attenuations are positive and subtracted. Frequencies are in Hz, distances
  in metres, values in `f64`.
- A result outside the validity domain of its model carries a flag. NaN and
  infinity are errors.
- The distance solver takes the function to invert as a parameter.

## Tests

| Test | Place |
|---|---|
| Case study, tolerance 0.1 dB and 1 m | `crates/physics/tests/case_study.rs` |
| Three scenarios and mitigations against the oracle, within its rounding (0.01 dB, 0.01 m) | `crates/scenarios/tests/reference.rs` |
| Exported tables against the oracle | `crates/export/tests/oracle.rs` |
| Exported tables, byte for byte against a copy | `crates/export/tests/golden.rs` |
| Unit and property tests | next to the code |

Both oracle tests run `tools/oracle/case_study.py` in a temporary directory and
read its CSV tables. The tests need `python3`.

`crates/export/tests/golden` holds the tables that the report quotes. A wanted
change of a default replaces these files in the same commit.

## Dependencies

| Dependency | Use |
|---|---|
| `leptos` 0.8, feature `csr` | user interface |
| `web-sys`, `js-sys` 0.3, `wasm-bindgen` 0.2, `wasm-bindgen-futures` 0.4 | loading and saving files |
| `serde` 1, `toml` 1 | scenario files |
| Leaflet 1.9.4 (JavaScript, vendored) | map |
| Arimo (font, vendored, SIL Open Font License 1.1) | text of the page |

`Cargo.lock` fixes the exact versions. Property tests sweep fixed ranges and need no crate.

`deny.toml` ignores RUSTSEC-2024-0436: `paste`, used by leptos at build time,
is unmaintained and has no known flaw.

## Gates

```sh
cargo xtask style
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo clippy -p web --target wasm32-unknown-unknown --locked -- -D warnings
cargo test --workspace --locked
cargo llvm-cov -p physics -p scenarios --locked --fail-under-lines 100
cargo deny check
(cd crates/web && trunk build --release --locked)
cargo mutants                  # local only, before closing a core change
```

Cargo also prints warnings about manifests, which `-D warnings` does not turn
into errors. They count as defects.

CI runs every gate but `cargo mutants`. It builds the page through the Docker
image and checks that the image serves it. It also runs `zizmor` on the workflow
and `shellcheck` on the release scripts.
