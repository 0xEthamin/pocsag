# Docker image, version @VERSION@

`pocsag-@VERSION@.tar.gz` is the image for x86-64 Linux, exported with
`docker save`. It is the image that CI tested and published.

## Run it offline

```sh
docker load --input pocsag-@VERSION@.tar.gz
docker run --rm --pull never --read-only --cap-drop ALL \
    --security-opt no-new-privileges -p 127.0.0.1:8080:80 pocsag:@VERSION@
```

Then open <http://localhost:8080>.

## Published copy

    @REPOSITORY@@@DIGEST@

Tags at publication: @TAGS@. The digest identifies the image, a tag can move.

The registry holds a signed provenance. To check with the GitHub CLI that the
workflow of the repository built the image:

```sh
gh attestation verify oci://@REPOSITORY@@@DIGEST@ --repo @SOURCE@
```
