# DAB+ / POCSAG compatibility, version @VERSION@

This archive is the complete software deliverable of the project. The tool is a
web page that computes in the browser. It needs no account and no network
access. Only the detailed map tiles come from the Internet, and two images of
Metz replace them offline.

## Open the tool

Browsers refuse to run the page from a double click on `index.html`, because it
loads WebAssembly. A local web server is enough. Run one of these commands in
this directory, then open <http://localhost:8080>.

With Python:

```sh
python3 -m http.server 8080 --bind 127.0.0.1 --directory site
```

With Docker, offline:

```sh
docker load --input image/pocsag-@VERSION@.tar.gz
docker run --rm --pull never -p 127.0.0.1:8080:80 pocsag:@VERSION@
```

## Contents

| Path | Content |
|---|---|
| `README.md` | Presentation of the project |
| `docs/MODEL.md` | Physical model: mechanisms, equations, validity domains |
| `docs/ASSUMPTIONS.md` | Every default number, with its source or the label "Assumption" |
| `docs/VERIFICATION.md` | Comparison with the case study of the course, test coverage |
| `docs/ARCHITECTURE.md` | Structure of the code, technical decisions, tests |
| `scenarios/` | The three scenarios of the report, which the page can load |
| `site/` | The built page, for any static web server |
| `image/` | The same page as a Docker image, and how to run and verify it |
| `api/index.html` | Documentation of the code, readable without a server |
| `coverage/html/index.html` | Line by line test coverage of the computation crates `physics` and `scenarios` |
| `coverage/summary.txt` | The same coverage as a table |
| `source/` | Source code at commit `@COMMIT@` |
| `CHECKSUMS` | SHA-256 of every other file |
| `LICENSE` | MIT licence of the code. `README.md` lists the third-party material |

To read the project in order: `README.md`, `docs/MODEL.md`,
`docs/ASSUMPTIONS.md`, then `docs/VERIFICATION.md`.

## Check the files

```sh
sha256sum --check --quiet CHECKSUMS
```
