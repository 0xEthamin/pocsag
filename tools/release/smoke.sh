#!/usr/bin/env bash
# Checks that an image serves the page on port 80, without root or capability.
# The container runs with the restrictions of compose.yaml.
#
# usage: smoke.sh IMAGE
set -euo pipefail

image=${1:?usage: smoke.sh IMAGE}

container=$(docker run --detach --read-only --cap-drop ALL \
    --security-opt no-new-privileges --publish 127.0.0.1::80 "$image")
trap 'docker rm --force "$container" >/dev/null' EXIT

user=$(docker inspect --format '{{.Config.User}}' "$container")
if [[ "$user" != 65532:65532 ]]
then
    echo "error: the container runs as '$user'" >&2
    exit 1
fi

address=$(docker port "$container" 80/tcp)
page=$(curl --fail --silent --show-error --retry 10 --retry-all-errors --retry-delay 1 \
    "http://$address/") || { docker logs "$container" >&2; exit 1; }

# The page and each file that it names must be served.
files=$(grep --only-matching --extended-regexp "[\"'][A-Za-z0-9_./-]+\.(js|wasm|css)[\"']" \
    <<<"$page" | tr --delete "\"'" | sort --unique)
for expected in '\.wasm$' 'leaflet\.js$' 'leaflet\.css$' 'site-map\.js$'
do
    grep --quiet "$expected" <<<"$files" \
        || { echo "error: the page names no file $expected" >&2; exit 1; }
done
while read -r file
do
    curl --fail --silent --show-error --output /dev/null "http://$address/${file#./}" \
        || { echo "error: $file is missing" >&2; exit 1; }
done <<<"$files"
echo "smoke: $image serves the page and $(wc --lines <<<"$files") files on port 80 as $user"
