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

Compilation shares a bounded worker pool across type checking, Effect solving,
FIR analysis and code generation. In a profile, `compiler.worker_threads_created`
counts those threads once. `abc.worker_threads_created` counts just the threads
started during code generation. The SDK reader can use separate I/O workers.

Within one compilation, Runtime links the same structurally verified bytes
that the compiler emitted. The receipt and the cached manifest carry no
in-process proof. Opening an external bundle always verifies the module again.
Publication stages complete files and replaces each path atomically, with the
manifest last. Like other rebuildable compiler outputs, the files may need
recompilation after a power failure. This does not change application storage.

## Compiling against the installed standard library

An unused import is checked against the SDK interface. Executable bodies are
loaded for checked calls and values, including implicit operations. Resident
sessions can reuse one checked SDK view per provider for an identical manifest
and definition closure. Each consumer still gets its own ABI and type checks.

The compiler and the interpreter share a per-user disk cache of raw SDK objects.
`--cache-root` controls the project cache. To relocate the shared object packs,
set `ETAS_STD_CACHE_ROOT`. The default is `$XDG_CACHE_HOME/etas/std-objects`
or `$HOME/.cache/etas/std-objects`. Publishers retain at most 64 packs and
512 MiB in total, evicting older publications first. Pack hits authenticate
each object against the installed SDK and select the required definitions anew.

| `--cache` | Read SDK packs | Publish SDK packs |
| --- | --- | --- |
| `off` | No | No |
| `read-only` | Yes | No |
| `write-only` | No | Yes |
| `auto`, `read-write` | Yes | Yes |

`auto` permits shared packs even when the workspace has no cache directory.
The installed SDK remains the authoritative input in every mode. In a
`--profile-out` report, `std.object_pack_cache_hit` records disk pack reuse
and `std.checked_view_hit` records in-process view reuse. The
`std.assemble_checked_objects`, `std.link_checked_view` and
`std.consumer.link_for_execution` spans distinguish assembly, definition
filtering within assembly and caller linking.

## Inspect an ABC source map

ABC CLI 0.36.4 reads bundles with either legacy JSON maps (schema 1) or
compact binary maps (schema 2). Upgrade the consuming CLI before deploying
schema 2 bundles. `exec` validates compact maps without expanding call chains.
To measure startup, run `etas --profile-out profile.json exec --backend abc app.abc`.
The `abc.load` span includes file reads, map authentication, Runtime verification
and linking, host declarations, and map validation. The separate `abc.run`
span includes host setup and the entire application lifetime.

Use `dump abc-map` to read either format.
The command reads only the map and writes one JSON object to standard output.

```sh
etas dump abc-map app.abc.map > app.source-map.json
```

`module` holds the module SHA-256. Each entry in `locations` maps a function
and program counter to an `origin` index in `origins`, which records source
spans and call chains. Keep the original map with the application because
the manifest authenticates the published representation.

## Console programs

For a trusted Console program, grant access to standard streams with
`console`. The CLI connects only the streams requested by verified Console
bindings. Access to Console and Terminal is disabled by default.

```sh
printf '%s\n' '{"console":true}' > console.json
etas compile -O2 --target abc -o conversation.abc .
etas --quiet exec --backend abc --abc-report-out result.json --policy console.json conversation.abc
```

The console passes UTF-8 to the process. A line includes its terminating
newline when present. Reading at EOF returns an empty string. The host
flushes each write. Use human output with `--quiet` to show just the
program's output. Add `--abc-report-out PATH` to save the final execution
result as JSON without mixing it into the program's output. This also works
with `run`.

For a terminal session, grant `terminal` and connect stdin and stdout to
the same terminal. The runtime keeps I/O in memory. The legacy policy fields
`retain_console_io` and `retain_terminal_io` are accepted and ignored.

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

New ABC artifacts use the same `std.memory` methods, schema fingerprints and
codecs as the interpreter. Both backends can read a shared SQLite store when
the stable region, path, types and codec versions match. Pure codec calls
do not require a storage backend.

Artifacts using `etas.memory.v1.*` retain their original format. There is no
automatic migration. Back up existing ABC databases and use a matching older
artifact to export the data before importing it into a fresh directory.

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

The `model` policy provides the default model at an OpenAI-compatible
Chat Completions endpoint. Each step makes one model request. The default
controller runs declared tools in the guest and submits the results in the
next step. Text and typed JSON outputs are supported. For a
local test server, the policy can explicitly permit private addresses.

```json
{
  "max_tool_rounds": 12,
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

With the ABC compiler and host 0.5.8, add `models` to authorize other
OpenAI-compatible endpoints for the same process. Each entry uses its own
environment variable, network policy and output limit. For example, this
policy sends `model = "review"` to the second endpoint.

```json
{
  "model": {
    "name": "writer", "allowed_models": ["writer", "summary"],
    "base_url": "https://one.example/v1", "api_key_env": "WRITER_KEY"
  },
  "models": [
    { "name": "review", "base_url": "https://two.example/v1", "api_key_env": "REVIEW_KEY" }
  ]
}
```

Each entry grants its `name` alone or the IDs in its `allowed_models` list,
which must include that name. IDs must be unique across the entire policy.
An inference uses the explicit model ID, the method's `@model`, the agent's
`@model`, or the default, in that order. Each task retains its selection
across tool rounds. A policy with only `models` has no implicit default.
The original single `model` configuration without `allowed_models` keeps
its model lock. Unlisted IDs fail before any HTTP request.

The top-level `max_tool_rounds` controls the default controller's tool
rounds per inference. It defaults to 8 and accepts 1 through 4096.
`etas run --backend abc` and `etas exec --backend abc` accept
`--max-tool-rounds N` to override that policy value. A round can contain
multiple calls. The final request after the last allowed round keeps the
conversation history and offers no new tools. A custom `Agentic.step`
handler controls its own loop. Tools remain subject to separate grants
for any files, commands or other services they use.

The optional top-level `current_session` string supplies the implicit
session identifier for `Message.new` and `std.agent.session.current_session()`.
Message construction requires the clock grant. Without an implicit session,
new messages have `session = None`.

Clipboard writes require an independent `"clipboard_write_text": true`
grant. The SDK returns `Err(ClipboardError.Denied)` when this grant is
absent. The grant provides no access to clipboard reads.

## Execution and migration

Starting with the combined 0.34.0 SDK, ABC keeps procedure state in memory.
The CLI waits for the program to finish, including while it waits for a
timer, terminal input or a channel notification. The runtime wakes the
guest when the operation completes.

`--data-dir` selects the SQLite Memory directory, which defaults to
`.etas/abc-runtime` inside the workspace. Protect the directory as private
application data. To require in-process Memory, use `--volatile` with
`"memory_backend":"memory"` and omit `--data-dir`. All other host services
still require their own policy grants.

Recompile older bundles for the new runtime. A new process cannot reconnect
to a previous procedure. The CLI reports `EABC_RESUME` for
`resume --backend abc`. Use the matching older SDK to finish any pending
procedures before upgrading. Check the outcome of external operations
before restarting a program that may have already performed them.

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
