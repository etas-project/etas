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

For a trusted Console program, set `console` to allow access to standard
streams and `retain_console_io` to consent to storing input and output.
Both settings default to false. The CLI connects only the streams requested
by verified Console bindings. Protect the state directory and its backups
as private application data. Use a separate directory for each application.

```sh
printf '%s\n' '{"console":true,"retain_console_io":true}' > console.json
etas compile -O2 --target abc -o conversation.abc .
etas --quiet exec --backend abc --data-dir conversation-state --policy console.json conversation.abc
```

The console passes UTF-8 to the process. A line includes its terminating
newline when present. Reading at EOF returns an empty string. The host
flushes each write. Use human output with `--quiet` to show just the
program's output. JSON reports share stdout with program output.
For a terminal session, set `terminal` and `retain_terminal_io` to true
and connect both stdin and stdout to the same terminal. This separately
authorizes the terminal provider and the retention of its I/O.

The CLI keeps the host alive while a Console, Terminal or task channel program waits
for input, a channel notification or a timer. The runtime wakes the guest
when the operation completes. A new CLI process cannot reconnect the old
process's standard streams or in-memory channel state.

## Memory stores

Memory access requires an explicit `memory_backend` in the ABC policy.
Choose `"memory"` for a fresh in-process store or `"sqlite"` for
`etas-memory.sqlite3` in the runtime's data directory. Keep that directory
private to the application. The numeric `memory` field still controls the
runtime's memory budget.

```sh
printf '%s\n' '{"memory_backend":"sqlite"}' > storage.json
etas exec --backend abc --data-dir app-state --policy storage.json app.abc
```

The ABC store uses string keys and a fingerprint of the checked key and value
layouts. Its encoded values are specific to ABC. Use a fresh database when
switching from an interpreter application.

## Filesystem regions

Bind each checked `std.fs.Region` by its fully qualified type name in
`dirs`. A relative directory is resolved from the policy file. The directory
must exist. Its default grant allows listing entries, reading file contents
and reading metadata. The runtime applies its reply size limit even to reads
and directory listings without an explicit SDK limit.

Both `write_bytes` and `atomic_replace` can replace a directory entry. To
permit those operations, include the region in both `writable` and
`namespace`. The following example grants read-only access to the project
and permits writes in a separate output directory.

```json
{
  "dirs": {"app.Project": "./project", "app.Output": "./output"},
  "writable": ["app.Output"],
  "namespace": ["app.Output"]
}
```

Save this policy as `filesystem.json` and pass `--policy filesystem.json`
to `etas exec --backend abc`. Keep the runtime's state directory outside
the guest's filesystem regions.

## Commands and PTY sessions

By default a command request is denied when the program makes the call.
Enable only the executable paths the program needs. Each grant allows
arbitrary arguments to that executable. This policy allows a trusted
program to invoke `printf` with a ten-second operation timeout.

```json
{
  "command": {
    "isolation": "trusted-unconfined",
    "allowed_programs": ["/usr/bin/printf"],
    "timeout_ms": 10000
  }
}
```

With `trusted-unconfined`, child processes have the host user's access
to the system. Directory grants alone do not contain them. Select
`landlock` to require the platform sandbox. The host rejects launches
when it cannot provide the requested isolation. Linux PTY sessions
currently require `trusted-unconfined`.

Use `dirs` for explicit working directories. The optional `command.profile`
must match the requested sandbox name and defaults to `default`.
Guest-specified environment variables are disabled. Background handles
belong to the running procedure. Reconnect works for an ordinary child
process in that session. On shutdown the host stops remaining children.

## Models and clipboard

The `model` policy authorizes a single model name at an OpenAI-compatible
Chat Completions endpoint. Each inference makes one attempt. Text and
typed JSON outputs are supported. This path does not run tools. For a
local test server, the policy can explicitly permit private addresses.

```json
{
  "model": {
    "base_url": "http://127.0.0.1:8080/v1",
    "name": "mock",
    "allow_private": true,
    "max_output_tokens": 1024
  }
}
```

For a server that requires a bearer token, set `model.api_key_env` to the
name of its environment variable. The guest cannot select the endpoint
or credential source. Without a model policy, the program can start and
use other features, and any inference request is denied.

Clipboard writes require an independent `"clipboard_write_text": true`
grant. The SDK returns `Err(ClipboardError.Denied)` when this grant is
absent. The grant provides no access to clipboard reads.

## In-memory execution

Use `etas exec --backend abc --volatile app.abc` for short-lived computation
that can be restarted from scratch. The same flag works with `run`. The ABC
runtime keeps procedure state in memory and waits for local tasks to finish.
This mode supports local agents, channels, in-memory Memory and the authorized
clock. Host policy checks still apply. Console, Terminal, persistent Memory,
filesystem, commands, clipboard, messaging and models require the default
durable mode. Omit `--data-dir` when using `--volatile`. Volatile procedures
cannot be resumed.

## Waiting and recovery

```sh
etas --format json run --backend abc --data-dir state timer.es
etas --format json resume --backend abc --data-dir state PROCEDURE_ID
```

A waiting procedure returns code 5, `status = Waiting`, a `procedure_id`
and an optional `deadline_ns`. Resume the same ID from the same store when
ready. The default store is `.etas/abc-runtime` inside the workspace.
On Unix the runtime binds a control socket at `DATA_DIR/abc.sock`. For
deeply nested workspaces use a short relative `--data-dir` on both commands
so the socket address fits the operating system's path limit.
`--policy PATH` supplies the host policy for this invocation. A changed policy
can deny a resumption. When `in_doubt` is true, reconcile the external
outcome before issuing a new operation. Starting a fresh run can repeat it.

## Current target

The first target supports single-module bundles, scalar and statically known
aggregate layouts, a bounded UTF-8 argv packet, statically resolved handlers,
local agents, direct structured child tasks, dynamic arrays, UTF-8 strings,
SDK iterator chains and stored `std.collections.Iter` values. Registered
host services require the grants described above. Monotonic clock access
requires `"clock": true`.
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
