#!/usr/bin/env python3
"""Measure a compiled Etas process at its first input wait on Linux."""

import argparse
import json
import os
from pathlib import Path
import selectors
import statistics
import subprocess
import tempfile
import time

MANIFEST = """[package]
name = "ready-probe"
version = "0.1.0"
edition = "2026"
[source]
root = "src"
[runtime]
default_profile = "local"
[runtime.profiles.local.policy]
mode = "local-static"
rules = ["console=allow"]
[[bin]]
name = "ready"
module = "app.main"
flow = "main"
"""

SOURCE = """module app.main;
public flow main(args: Array<string>) -> i32 {
    std.io.println("READY");
    let line = std.io.read_line();
    return 0;
}
"""


def measure(binary, artifact, root, env):
    command = [binary, "--no-config", "--profile-out", root / "exec.json",
               "exec", artifact, "--profile", "local", "--allow-effects"]
    started = time.monotonic()
    with (root / "exec.stderr").open("w+") as errors, subprocess.Popen(
        command, cwd=root, env=env, stdin=subprocess.PIPE,
        stdout=subprocess.PIPE, stderr=errors,
    ) as child:
        try:
            with selectors.DefaultSelector() as selector:
                selector.register(child.stdout, selectors.EVENT_READ)
                if not selector.select(timeout=120) or child.stdout.readline() != b"READY\n":
                    errors.seek(0)
                    raise RuntimeError(f"exec did not reach READY: {errors.read()}")
            ready_ms = round((time.monotonic() - started) * 1000, 2)
            fields = {}
            for line in Path(f"/proc/{child.pid}/smaps_rollup").read_text().splitlines():
                name, _, amount = line.partition(":")
                if name in ("Rss", "Anonymous"):
                    fields[name] = int(amount.split()[0])
            child.communicate(input=b"\n", timeout=60)
            if child.returncode:
                errors.seek(0)
                raise RuntimeError(errors.read())
            return {"rss_kib": fields["Rss"], "anonymous_kib": fields["Anonymous"], "ready_ms": ready_ms}
        finally:
            if child.poll() is None:
                child.kill()
                child.wait()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", required=True, type=Path)
    parser.add_argument("--baseline", type=Path)
    parser.add_argument("--runs", default=3, type=int)
    parser.add_argument("--max-rss-mib", type=float, help="Fail if any current median exceeds this limit")
    args = parser.parse_args()
    if args.runs < 1:
        parser.error("--runs must be positive")
    binaries = {"current": args.binary.resolve()}
    if args.baseline:
        binaries["baseline"] = args.baseline.resolve()
    results = []
    with tempfile.TemporaryDirectory(prefix="etas-exec-memory-") as tmp:
        for unused in (0, 1000):
            root = Path(tmp) / str(unused)
            source = root / "src/app/main.es"
            source.parent.mkdir(parents=True)
            source.write_text(SOURCE + "".join(
                f"flow unused_{n}(x: i32) -> i32 {{ return x + {n}; }}\n" for n in range(unused)
            ))
            (root / "etas.toml").write_text(MANIFEST)
            env = {**os.environ, "XDG_STATE_HOME": str(root / "state")}
            samples = {label: [] for label in binaries}
            for label, binary in binaries.items():
                subprocess.run([binary, "--no-config", "compile", ".", "--flow", "main",
                                "-o", root / label], cwd=root, env=env, check=True, stdout=subprocess.DEVNULL)
            order = list(binaries.items())
            for index in range(args.runs):
                for label, binary in (order if index % 2 == 0 else reversed(order)):
                    samples[label].append(measure(binary, root / label, root, env))
            for label, values in samples.items():
                results.append({"version": label, "unused_flows": unused,
                                "artifact_bytes": (root / label).stat().st_size,
                                "median_rss_kib": statistics.median(v["rss_kib"] for v in values),
                                "median_anonymous_kib": statistics.median(v["anonymous_kib"] for v in values),
                                "median_ready_ms": statistics.median(v["ready_ms"] for v in values),
                                "samples": values})
    print(json.dumps(results, indent=2))
    return int(args.max_rss_mib is not None and any(
        row["median_rss_kib"] > args.max_rss_mib * 1024 for row in results if row["version"] == "current"
    ))


if __name__ == "__main__":
    raise SystemExit(main())
