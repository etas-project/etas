#!/usr/bin/env python3
"""Package a matching, installed compiler and source SDK for distribution."""

import argparse
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import tarfile


def sha256(path):
    digest = hashlib.sha256()
    with path.open("rb") as stream:
        for block in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(block)
    return digest.hexdigest()


def archive_owner(member):
    member.uid = member.gid = 0
    member.uname = member.gname = ""
    return member


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--prefix", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--version", required=True)
    parser.add_argument("--target", required=True)
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[2]
    prefix = args.prefix.resolve()
    output = args.output.resolve()
    output.mkdir(parents=True, exist_ok=True)
    binary = prefix / "bin/etas"
    version = subprocess.check_output([str(binary), "--version"], text=True).strip()
    assert version == "etas " + args.version, version
    manifest, = (prefix / "lib/etas").glob("*/std/manifest.json")
    packages = json.loads(subprocess.check_output(
        ["cargo", "metadata", "--locked", "--offline", "--filter-platform", args.target,
         "--format-version", "1"],
        cwd=root,
    ))["packages"]
    names = {"etas_cli", "etas_driver", "etas_frontend", "etas_effects",
             "etas_interpreter", "etas_core", "etas_std"}
    receipt = {
        "version": args.version,
        "target": args.target,
        "revision": subprocess.check_output(
            ["git", "rev-parse", "HEAD"], cwd=root, text=True).strip(),
        "rustc": subprocess.check_output(["rustc", "--version"], text=True).strip(),
        "packages": {package["name"]: {"version": package["version"],
                                      "source": package["source"]}
                     for package in packages if package["name"] in names},
        "compiler_sha256": sha256(binary),
        "sdk_manifest": str(manifest.relative_to(prefix)),
        "sdk_manifest_sha256": sha256(manifest),
    }
    (prefix / "toolchain.json").write_text(json.dumps(receipt, indent=2) + "\n")
    licenses = prefix / "share/licenses/etas"
    licenses.mkdir(parents=True, exist_ok=True)
    for filename in ["LICENSE-MIT", "LICENSE-APACHE"]:
        shutil.copyfile(root / filename, licenses / filename)
    # SDK contents are public toolchain data, also readable when installed by
    # root and used by a different account or a container's mounted-workspace UID.
    for path in [prefix, *prefix.rglob("*")]:
        if not path.is_symlink():
            executable = path.is_dir() or path.stat().st_mode & 0o111
            path.chmod(0o755 if executable else 0o644)
    name = "etas-sdk-" + args.version + "-" + args.target
    asset = output / (name + ".tar.gz")
    with tarfile.open(asset, "w:gz") as archive:
        for entry in ["bin", "lib", "share", "toolchain.json"]:
            archive.add(prefix / entry, arcname=name + "/" + entry, filter=archive_owner)
    (output / (name + ".json")).write_text(json.dumps(receipt, indent=2) + "\n")
    print(asset, flush=True)


if __name__ == "__main__":
    main()
