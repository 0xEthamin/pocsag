`pocsag-@VERSION@.zip` is the complete software deliverable. Start with its
`INDEX.md`.

It holds the built page, the Docker image for offline use, the documentation,
the code documentation, the coverage report, the three scenarios and the source
code.

## Docker image

Tags: @TAGS@

```sh
docker pull @REPOSITORY@@@DIGEST@
gh attestation verify oci://@REPOSITORY@@@DIGEST@ --repo @SOURCE@
```
