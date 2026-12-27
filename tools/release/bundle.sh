#!/usr/bin/env bash
# Assembles the release: pocsag-VERSION.zip and the text of the GitHub release.
#
# usage: bundle.sh OUT_DIR, with these environment variables:
#   VERSION     version without the leading v, such as 0.1.0
#   IMAGE       local Docker image to export, already tested
#   REPOSITORY  registry name of the published image, without tag
#   DIGEST      digest of the published image, sha256:...
#   TAGS        published tags, separated by spaces
#   SOURCE      GitHub repository, owner/name
#
# The page of site/ comes out of IMAGE, so both are the same build. source/
# holds the commit HEAD: the tree must have no change for a real release.
set -euo pipefail

out=${1:?usage: bundle.sh OUT_DIR}
: "${VERSION:?}" "${IMAGE:?}" "${REPOSITORY:?}" "${DIGEST:?}" "${TAGS:?}" "${SOURCE:?}"
[[ "$VERSION" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] \
    || { echo "error: '$VERSION' is not X.Y.Z" >&2; exit 1; }
[[ "$DIGEST" =~ ^sha256:[0-9a-f]{64}$ ]] \
    || { echo "error: '$DIGEST' is not a digest" >&2; exit 1; }

mkdir -p "$out"
out=$(realpath "$out")
cd "$(dirname "$0")/../.."
name=pocsag-$VERSION
commit=$(git rev-parse HEAD)
if [[ -n "$(git status --porcelain)" ]]
then
    echo "warning: uncommitted changes, source/ holds only the commit $commit" >&2
fi

work=$(mktemp --directory)
container=
cleanup()
{
    rm --recursive --force "${work:?}"
    if [[ -n "$container" ]]
    then
        docker rm "$container" >/dev/null
    fi
}
trap cleanup EXIT
root=$work/$name
mkdir -p "$root"/{docs,api,coverage,scenarios,image,source}

# Fills the @NAME@ fields of a template. No value holds a | or a &.
fill()
{
    sed -e "s|@VERSION@|$VERSION|g" -e "s|@COMMIT@|$commit|g" -e "s|@DIGEST@|$DIGEST|g" \
        -e "s|@REPOSITORY@|$REPOSITORY|g" -e "s|@SOURCE@|$SOURCE|g" \
        -e "s|@TAGS@|\`${TAGS// /\`, \`}\`|g" "tools/release/$1"
}

cp README.md LICENSE "$root"
cp docs/{MODEL,ASSUMPTIONS,VERIFICATION,ARCHITECTURE}.md "$root/docs"
cp scenarios/{reference,power,receiver}.toml "$root/scenarios"
fill INDEX.md >"$root/INDEX.md"

cargo clean --doc --quiet
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --exclude xtask --no-deps --locked
cp --recursive target/doc/* "$root/api"
cat >"$root/api/index.html" <<'HTML'
<!DOCTYPE html>
<html lang="en">
<meta charset="utf-8">
<title>Code documentation</title>
<h1>Code documentation</h1>
<ul>
<li><a href="physics/index.html">physics</a>: computation core</li>
<li><a href="scenarios/index.html">scenarios</a>: studies of the report and scenario files</li>
<li><a href="figures/index.html">figures</a>: plots, maps and tables</li>
<li><a href="export/index.html">export</a>: command that writes the data of the report</li>
<li><a href="web/index.html">web</a>: user interface</li>
</ul>
</html>
HTML

cargo llvm-cov -p physics -p scenarios --locked --fail-under-lines 100 \
    --html --output-dir "$root/coverage"
cargo llvm-cov report -p physics -p scenarios --summary-only >"$root/coverage/summary.txt"

container=$(docker create "$IMAGE")
docker cp --quiet "$container:/public" "$root/site"
docker tag "$IMAGE" "pocsag:$VERSION"
docker save "pocsag:$VERSION" | gzip --no-name >"$root/image/$name.tar.gz"
fill IMAGE.md >"$root/image/README.md"

git archive --format=tar.gz --prefix="$name/" --output="$root/source/$name.tar.gz" HEAD

(
    cd "$root"
    find . -type f -printf '%P\0' | sort --zero-terminated \
        | xargs --null sha256sum >"$work/CHECKSUMS"
    mv "$work/CHECKSUMS" .
    sha256sum --check --quiet CHECKSUMS
)
(cd "$work" && zip --quiet --recurse-paths -X "$name.zip" "$name")
mv --force "$work/$name.zip" "$out/$name.zip"
fill NOTES.md >"$out/notes.md"
echo "bundle: $out/$name.zip, $(du --human-readable "$out/$name.zip" | cut --fields=1)"
