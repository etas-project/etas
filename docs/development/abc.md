# Optional ABC compiler and runtime

An ABC-enabled SDK adds a compiler target and a runtime backend. The default
CLI still builds and executes ETASAPP4 with the Etas interpreter. Run
`etas compile --help` to check whether a distribution includes `--target abc`.

## Inspect, compile and execute

Save this program in `main.es`.

```etas
flow pick(x: i32) -> i32 {
    if x > 0 { return 42; }
    return 0;
}

flow main(args: Array<string>) -> i32 {
    return pick(1);
}
```

```sh
etas dump fir -O2 main.es
etas dump fir --optimized -O2 main.es
etas --format json compile --target abc --jobs 2 -O2 -o app.abc main.es
etas --format json exec --backend abc --engine interp app.abc
etas --format json run --backend abc --engine auto main.es
```

The frontend supplies the full checked HIR and its existing HIR passes. The
compiler constructs and verifies typed SSA FIR before applying the requested
FIR optimizations. The two dumps expose FIR before and after that optimization.
Required protocol expansion and ABC verification follow the optimized dump.
`-O0` retains mandatory checks and lowering, `-O2` is the default, and
`--jobs` limits compiler workers. `--engine` selects runtime execution.
Strict `jit` requires a working LLVM backend.

The example returns 42 in the JSON `result` field. A successfully completed
process exits with code 0. Keep `app.abc`, `app.abc.map` and
`app.abc.manifest.json` together. The local compiler records a per-user
receipt. For cross-machine distribution, transfer the JSON compile result's
`digest` through a trusted channel and supply `--digest DIGEST` to `exec`.
The manifest authenticates the module and its source map. Execution checks the
format, entry ABI, service bindings and runtime policy independently.

## Console programs

An ABC process can use standard input, output and error when its runtime
policy grants the console capability. Explicitly enable it for a trusted
program that needs a terminal. Use a separate state directory for each
application. Treat its persisted input and output as private application data.

```sh
printf '%s\n' '{"console":true}' > console.json
etas compile -O2 --target abc -o conversation.abc .
etas --quiet exec --backend abc --policy console.json conversation.abc
```

The console passes UTF-8 to the process. A line includes its terminating
newline when present. Reading at EOF returns an empty string. The host
flushes each write. Use human output with `--quiet` to show just the
program's output. JSON reports share stdout with program output.
An application using terminal events or PTY operations requires additional
host services.

## Waiting and recovery

```sh
etas --format json run --backend abc --data-dir state timer.es
etas --format json resume --backend abc --data-dir state PROCEDURE_ID
```

A waiting procedure returns code 5, `status = Waiting`, a `procedure_id`
and an optional `deadline_ns`. Resume the same ID from the same store when
ready. The default store is `.etas/abc-runtime` inside the workspace.
`--policy PATH` supplies the host policy for this invocation. A changed policy
can deny a resumption. When `in_doubt` is true, reconcile the external
outcome before issuing a new operation. Starting a fresh run can repeat it.

## Current target

The first target supports single-module bundles, scalar and statically known
aggregate layouts, a bounded UTF-8 argv packet, statically resolved handlers,
local agents, direct structured child tasks, dynamic arrays, UTF-8 strings,
non-escaping SDK iterator chains, and registered clock and console operations.
The packet holds 1,024 bytes including a four-byte count and four-byte
length per argument. The guest constructs the array. Dynamic scheduling,
external providers without a registered ABI, and residual obligations
without a monitor produce diagnostics. Requesting ABC never silently
selects the Etas interpreter. Use `--format json` for diagnostic codes,
pass names and available source locations.

The combined distribution is built from the optimizing compiler repository
using a dedicated, locked Cargo workspace. This keeps the regular checkout
independent of optional repositories. SDK packagers must pass
`--abc-revision` and `--abc-lock` to `scripts/release/package_sdk.py`.
Combined archives use the `etas-sdk-abc-` prefix and record the compiler
revision and lock digest in `toolchain.json`.
