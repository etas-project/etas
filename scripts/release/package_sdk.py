#!/usr/bin/env python3
"""Package a matching, installed compiler and source SDK for distribution."""

import argparse
import hashlib
import json
from pathlib import Path
import re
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
    parser.add_argument("--abc-revision", help="Commit of the optional optimizing compiler")
    parser.add_argument("--abc-lock", type=Path, help="Combined lockfile used for an ABC build")
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[2]
    prefix = args.prefix.resolve()
    output = args.output.resolve()
    output.mkdir(parents=True, exist_ok=True)
    binary = prefix / "bin/etas"
    version = subprocess.check_output([str(binary), "--version"], text=True).strip()
    assert version == "etas " + args.version, version
    abc = "--backend" in subprocess.check_output(
        [str(binary), "--no-config", "exec", "--help"], text=True)
    if abc:
        if not args.abc_lock or not re.fullmatch("[0-9a-f]{40}", args.abc_revision or ""):
            parser.error("ABC builds require --abc-lock and a full --abc-revision")
    elif args.abc_lock or args.abc_revision:
        parser.error("the installed CLI does not support ABC")
    manifest, = (prefix / "lib/etas").glob("*/std/manifest.json")
    names = {"etas_cli", "etas_driver", "etas_frontend", "etas_effects",
             "etas_interpreter", "etas_core", "etas_std", "etas_utils",
             "etas_hir", "etas_hir_analysis", "etas_types", "etas_host",
             "etas_package", "etas_package_metadata", "etas_syntax"}
    # Both Linux SDKs include the desktop host. The UI extension and the VM
    # use the same Git revision but have independent crate versions.
    if "-linux-" in args.target:
        names.update({"abc-ui-platform", "abc-ui-protocol", "abc-ui", "abc-graphics",
                      "abc-device-protocol"})
    if abc:
        # The temporary workspace that built the ABC binary is gone by now.
        # Its lockfile includes the compiler and Runtime absent from the CLI workspace.
        try:
            import tomllib
        except ModuleNotFoundError:
            import tomli as tomllib
        with args.abc_lock.open("rb") as stream:
            packages = tomllib.load(stream)["package"]
        names.update({"etas_optimizing", "etas_abc_runtime", "abc-runtime",
                      "abc-format", "abc-isa", "abc-verify", "abc-engine", "abc-jit",
                      "etas_lowering", "etas_fir", "etas_fir_analysis", "etas_fir_opt",
                      "etas_fir_transforms", "etas_abstract_interp", "etas_abc_codegen"})
    else:
        packages = json.loads(subprocess.check_output(
            ["cargo", "metadata", "--locked", "--offline", "--filter-platform", args.target,
             "--format-version", "1"],
            cwd=root,
        ))["packages"]
    receipt = {
        "version": args.version,
        "target": args.target,
        "revision": subprocess.check_output(
            ["git", "rev-parse", "HEAD"], cwd=root, text=True).strip(),
        "rustc": subprocess.check_output(["rustc", "--version"], text=True).strip(),
        "packages": {package["name"]: {"version": package["version"],
                                      "source": package.get("source")}
                     for package in packages if package["name"] in names},
        "compiler_sha256": sha256(binary),
        "sdk_manifest": str(manifest.relative_to(prefix)),
        "sdk_manifest_sha256": sha256(manifest),
    }
    missing = names - receipt["packages"].keys()
    if missing:
        parser.error("SDK dependencies are missing " + ", ".join(sorted(missing)))
    if abc:
        receipt["abc"] = {
            "revision": args.abc_revision,
            "lock_sha256": sha256(args.abc_lock),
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
    name = ("etas-sdk-abc-" if abc else "etas-sdk-") + args.version + "-" + args.target
    asset = output / (name + ".tar.gz")
    with tarfile.open(asset, "w:gz") as archive:
        for entry in ["bin", "lib", "share", "toolchain.json"]:
            archive.add(prefix / entry, arcname=name + "/" + entry, filter=archive_owner)
    (output / (name + ".json")).write_text(json.dumps(receipt, indent=2) + "\n")
    print(asset, flush=True)


if __name__ == "__main__":
    main()
