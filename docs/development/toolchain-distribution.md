# Compiler and SDK distributions

Etas 0.30.4 distributes a matching compiler, interpreter and precompiled source
standard library. Installation and container startup do not rebuild Rust or
solve the standard library again.

## Container images

| Image | Contents | Default command |
| --- | --- | --- |
| `ghcr.io/etas-project/etas:0.30.4` | Compiler, interpreter and prepared standard library | `etas` |
| `ghcr.io/etas-project/etas-sdk:0.30.4` | The same toolchain, plus Git, Make and Python for application builds | `/bin/sh` |

Both tags contain `linux/amd64` and `linux/arm64` variants. Docker selects the
host architecture, including on Intel and Apple Silicon Macs running Docker.
Use a version tag or the manifest digest in `image-digests.txt` for a deployment.
The `latest` tag follows the most recently published toolchain.

From an application directory:

```sh
docker run --rm --user "$(id -u):$(id -g)" \
  -v "$PWD:/work" ghcr.io/etas-project/etas:0.30.4 \
  --no-config check .

docker run --rm --user "$(id -u):$(id -g)" \
  -v "$PWD:/work" ghcr.io/etas-project/etas-sdk:0.30.4 \
  /bin/sh -ec 'etas --no-config compile . -o app.artifact; etas --no-config exec app.artifact'
```

The toolchain lives at `/opt/etas`. A downstream Docker build can use the SDK
image as a build stage and the compiler image to execute the resulting artifact.
Runtime profiles, model credentials, grants and approval remain supplied by the
application and its operator.

When moving an application artifact to another container or account, give
`etas exec --digest HASH app.artifact` the BLAKE3 digest printed by the trusted
compile step. The local compilation receipt is private state and is not part of
the SDK. Recompile applications when changing the toolchain, SDK or target.

New GHCR packages are initially private. The package administrator must set
their visibility to Public in GitHub package settings to permit anonymous pulls.
The public GitHub release also supplies offline container archives, so a
downstream installation can load the images without registry credentials:

```sh
# Select linux-amd64 for Intel, or linux-arm64 for Apple Silicon / ARM Linux.
curl -fLO https://github.com/etas-project/etas/releases/download/v0.30.4/etas-images-0.30.4-linux-arm64.tar.gz
gzip -dc etas-images-0.30.4-linux-arm64.tar.gz | docker load
```

Each archive contains both versioned container images for the selected
architecture. Compare its SHA-256 with the release's `SHA256SUMS` before loading.

## Native SDKs

The native SDK archives include `bin/etas`, the prepared library under
`lib/etas`, licenses, and `toolchain.json` recording exact versions, source
revisions and compiler/SDK hashes.

| Platform | Archive |
| --- | --- |
| Linux x86_64 | `etas-sdk-0.30.4-x86_64-unknown-linux-gnu.tar.gz` |
| Linux ARM64 | `etas-sdk-0.30.4-aarch64-unknown-linux-gnu.tar.gz` |
| macOS Intel | `etas-sdk-0.30.4-x86_64-apple-darwin.tar.gz` |
| macOS Apple Silicon | `etas-sdk-0.30.4-aarch64-apple-darwin.tar.gz` |

For an Apple Silicon Mac:

```sh
curl -fLO https://github.com/etas-project/etas/releases/download/v0.30.4/etas-sdk-0.30.4-aarch64-apple-darwin.tar.gz
tar -xzf etas-sdk-0.30.4-aarch64-apple-darwin.tar.gz
export PATH="$PWD/etas-sdk-0.30.4-aarch64-apple-darwin/bin:$PATH"
etas --version
etas check .
```

Keep `bin` and `lib` together when moving an installation. Native macOS builds
target macOS 13 or newer and are validated on macOS 15. Linux native builds use
glibc 2.35 or newer. Linux container SDKs and native macOS SDKs are separate
targets; application artifacts must be compiled with their matching SDK.

## Publishing

The `Publish compiler and SDK` workflow runs on version tags and can also be
dispatched from `main`. It builds each platform on its native runner with Rust
1.99.1 and the committed dependency lockfile. Each job installs, relocates and
validates its SDK before packaging it. Linux jobs additionally compile and
execute a standard-library consumer inside both container images.

After all four native jobs pass, the workflow publishes the two multi-platform
manifests and a GitHub release with native SDKs, offline images, hashes and build
metadata. An existing published release is not overwritten. Draft releases can
be resumed after a failed publication.

### Local Linux build servers

The Linux builds can also run on local servers with persistent Cargo caches.
Use a native x86_64 server for `amd64` and a native ARM64 server for `arm64`;
macOS native SDKs still require a Mac. Build from the release's source revision
and locked dependencies, then run the same SDK validation and image smoke
checks used by the workflow. Existing build caches reduce compilation work;
image upload time still depends on the server's connection to GHCR.

After building, installing and validating the native SDK, a server with Docker
Buildx and a GHCR login can publish its architecture with the shared script:

```sh
export RUNNER_TEMP="$(mktemp -d)"
export GITHUB_REPOSITORY=etas-project/etas
# Use the same staging tag on both servers; choose amd64 or arm64 per server.
bash scripts/release/build_images.sh /absolute/path/to/validated-sdk dist \
  0.30.4 amd64 etas-project local-0.30.4
```

Once both architecture tags are uploaded, combine them without rebuilding:

```sh
for name in etas etas-sdk; do
  image="ghcr.io/etas-project/$name"
  docker buildx imagetools create --tag "$image:0.30.4" \
    "$image:local-0.30.4-amd64" "$image:local-0.30.4-arm64"
done
```

Publish a version through either the local process or the hosted workflow.
Keep its SDK archives, image digests, validation receipts and source metadata
together in the release.

A server without GHCR credentials can instead upload its offline image archive
to a GitHub release and dispatch `Publish locally built images`. Supply the
release tag, version, architecture and trusted archive SHA-256. That job only
downloads, verifies, loads and pushes the existing images; it does not build
Rust or the SDK. It publishes architecture-specific tags such as
`0.30.4-amd64` and attaches the registry upload timings to the release. Combine
architecture tags into a version manifest after both platforms are available.

To complete a full release around an existing local amd64 build, pass its
release tag as `prebuilt_linux_amd64_release` when dispatching `Publish compiler
and SDK`. The workflow verifies and reuses those release assets and already
uploaded amd64 images, builds ARM Linux and both native Mac SDKs, then publishes
the combined release without rebuilding amd64.
