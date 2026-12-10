#!/usr/bin/env bash
set -euo pipefail

prefix=$1
output=$2
version=$3
architecture=$4
namespace=$5
staging_tag=$6
context="${RUNNER_TEMP}/etas-image-context"
mkdir -p "$context" "$output"
cp -a "$prefix" "$context/etas-sdk"
revision=$(git rev-parse HEAD)

for variant in compiler sdk; do
    name=etas
    if [[ "$variant" == sdk ]]; then name=etas-sdk; fi
    image="ghcr.io/${namespace}/${name}"
    docker buildx build --load --provenance=false \
        --platform "linux/${architecture}" --target "$variant" \
        --build-arg "VERSION=${version}" --build-arg "REVISION=${revision}" \
        --build-arg "SOURCE_URL=https://github.com/${GITHUB_REPOSITORY}" \
        --file packaging/Dockerfile --tag "${image}:${version}" "$context"
    docker run --rm --entrypoint /opt/etas/bin/etas "${image}:${version}" --version
    docker run --rm --user "$(id -u):$(id -g)" \
        --volume "$PWD/scripts/ci/fixtures/std_sdk:/work:ro" \
        --entrypoint /bin/sh "${image}:${version}" -ec '
            etas --no-config --cache off --format json compile /work/collections.es \
                -o /tmp/sdk-smoke.artifact > /tmp/sdk-smoke-compile.json
            etas --no-config --cache off --format json exec /tmp/sdk-smoke.artifact
        ' > "${output}/${name}-linux-${architecture}-smoke.json"
    python3 - "${output}/${name}-linux-${architecture}-smoke.json" <<'PY'
import json, sys
report = json.load(open(sys.argv[1]))
assert report["diagnostics"] == [], report["diagnostics"]
assert report["value"]["value"] == "42", report["value"]
PY
    docker tag "${image}:${version}" "${image}:${staging_tag}-${architecture}"
    docker push "${image}:${staging_tag}-${architecture}"
done

# The release also carries public, offline images, independently of a
# registry account's package visibility or a downstream network connection.
docker save "ghcr.io/${namespace}/etas:${version}" \
    "ghcr.io/${namespace}/etas-sdk:${version}" \
    | gzip > "${output}/etas-images-${version}-linux-${architecture}.tar.gz"
