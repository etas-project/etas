# Effect System and Inference

Types classify values; effects classify computations. `I -> O ![E]` bounds
escaping effects after handling. Requested-action and ordered trace facts retain
handled behavior for authority and temporal checks. Rows and handlers are not
permission grants.

## 1. Core Model

An effect is a named class of action relevant to safety, cost, audit, or runtime authority. Etas does not have a separate source-level authority-token concept. Concrete resource authority is expressed with fine-grained, parameterized effect actions.

```text
CoreEffectRoot = Agentic | Network | FileIO | Command | Memory | Secret | Time | Human | Error<E>
EffectSet      = Set<EffectRef>
```

The core root set should stay small. These are standard declarations with
specified compiler/runtime contracts, not additional keywords or a requirement
to implement their entire API in the host. Effect declaration/extension, rows,
inference, and handling are language mechanisms; concrete standard names and
platform behavior follow the [library boundaries](01-overview.md#4-language-and-library-boundaries).
Roots are broad categories used for
effect-root extension, trace-spec/runtime-policy coverage, and high-level
summaries. This is not value subtyping.

| Root | Meaning |
|---|---|
| `Agentic` | Managed agent construction/calls and explicit model interaction |
| `Network` | Accesses external network resources |
| `FileIO` | Reads or writes files visible to the runtime |
| `Command` | Executes a sandboxed command or child process |
| `Memory` | Reads, writes, migrates, or performs storage compaction on typed persistent memory resources |
| `Secret` | Reads, decrypts, or reveals secret material |
| `Time` | Reads wall-clock time, sleeps, schedules, or uses timers |
| `Human` | Requests human input, approval, notification, or UI-mediated decisions |
| `Error<E>` | Raises a typed recoverable failure |

Session history reads and context publication are memory operations. Model
summarization requires an explicit `Agentic::infer` request recorded under
the ordinary default-handler rules. Reads, publication and retention cannot
implicitly trigger inference. Selecting an existing summary makes no model request.
See [Sessions And Conversations](03-agents-tools-prompts-memory.md#33-sessions-and-conversations).

Effect actions identify fine-grained authority. Rows, trace specs and runtime policies use static action references:

```text
EffectRef = EffectTag ("::" ActionName ("<" StaticEffectArgList ">")?)?

StaticEffectArg =
    TypeName
  | MemberIdentity
  | Literal
  | StableResourceName
  | StableResourcePath
  | CompileTimeConstant
  | "_"
```

Action references are static effect facts. Their `<...>` arguments are static
selectors, not runtime argument captures. A runtime local such as `path`,
`stream`, `topic`, `account`, or `req.host` must not appear inside an effect
row, trace spec, or runtime-policy action pattern unless it resolves to a
compile-time constant. Concrete runtime values are ordinary action payload
fields and are recorded in trace events for exact runtime checks.

For example:

```etas
![Network]
![AcademicSearch::search]
![Http::request<"github.com">]
![ProjectWorkspace::write<"reports/**">]
![Memory::read<ProjectMemory.Papers>]
![CompanyEmail::send<WorkAccount>]
![Error<IOError>]
```

`AcademicSearch::search` is covered by `Network`,
`ProjectWorkspace::write<"reports/**">` is covered by `FileIO`, and
`Memory::read<ProjectMemory.Papers>` is covered by `Memory`. Trace specs may
target either broad roots or narrow action instances.

`![Http]` covers all current and future actions under `Http`; `![Http::request<_>]` covers only `request` for any argument. Rows, trace specs and runtime policies use tags or qualified actions, never `Http::*`. Rows are positive upper bounds, not deny lists:

```etas
![Http, ProjectWorkspace::read<"docs/**">]      // valid
![Http, -Http::request<_>]                      // invalid
```

Use trace specs for rejection and contextual constraints:

```etas
spec ReadOnlyWeb: trace =
    +Http
    & -Http::request<"POST", _>
    & -Http::upload<_>;
```

### 1.1 Minimal Standard Actions

Use `std.effects` for standard effect declarations, except `Async` in
`std.task` and `ChannelOps` in `std.task.channel`. Prelude and legacy
`std.runtime.effects` re-exports preserve identity. Only primitive endpoints
require host execution. Wrappers and handlers can be ordinary Etas code.

| Root / effect | Minimal standard actions | Typical authority |
|---|---|---|
| `Console extends FileIO` | `stdin_read_line`, `stdin_read_all`, `stdin_read_line_limited`, `stdin_read_all_limited`, `stdout_write`, `stderr_write`, `stdout_flush`, `stderr_flush`, `is_terminal` | [Console I/O](03-agents-tools-prompts-memory.md#24-standard-io). Bounded reads and flushes need the corresponding input or output grant. |
| `Env` | `get`, `platform` | [Environment observations](19-standard-library.md#62-environment-and-logging) under separate name and platform grants |
| `Log` | `emit` | [Structured logging](19-standard-library.md#62-environment-and-logging) to an admitted sink |
| `Terminal extends FileIO` | `open`, `close`, `size`, `capabilities`, `configure`, `read_event`, `write`, `flush` | Current-terminal modes, typed input and managed output; not child-process PTY |
| `Approval extends Human` | `request`, `review_commands` | Human decisions and scoped command review |
| `Clock extends Time` | `now`, `monotonic`, `sleep` | Wall-clock observations, monotonic samples and timers |
| `Random` | `entropy` | Protected platform entropy; deterministic seeded generators do not perform this action |
| `Memory` | `read<R>`, `write<R>` | Typed memory regions and stores |
| `Session extends Memory` | `read`, `append`, `reconcile_append`, `publish`, `reconcile`, `acquire`, `handoff`, `release` | [History, context and leases](19-standard-library.md#154-session-history-and-context-publication). Append requires history-write authority. |
| `Secret` | `read<K>`, `use<K>` | Host-mediated secret handles and non-revealing secret-backed operations |
| `Command` | `run<S>`, `start<S>`, `reconnect<S>`, `start_pty<S>`, `reconnect_pty<S>`, `read_pty<S>`, `write_pty<S>`, `resize_pty<S>`, `stop_pty<S>` | Sandboxed execution and managed PTY operations; `S` selects the sandbox profile |
| `Agentic` | `infer<C, O>`, `step<C, O>` | Full-loop and single-generation model interaction requested actions, where `C` is an agent method identity |
| `Error<E>` | `raise` | Typed recoverable failure |
| `Async` | `yield`, `await<T, E>` | Scope-bound task scheduling control, not an external-authority grant |
| `Inject<T>` | `get(name: string)` | Field/parameter or explicit dependency request; no default provider or authority grant |

`std.task.Async` defaults support managed execution; custom handlers use `as k` and checked transfer without hiding child-work effects or adding broad authority. See [Task APIs](19-standard-library.md#2-task-and-scheduling-apis).

Terminal is a FileIO extension, not Console or a new root. Console grants alone do not admit terminal takeover. [Current Terminal Sessions](19-standard-library.md#146-current-terminal-sessions) defines action signatures and residual `Error<TerminalError>`; with_suspended composes configure with resource cleanup. Scoped/default handling retains requested actions, endpoint ownership, trace/policy checks and cancellation; live sessions are payloads, never static selectors. Display-column algorithms are pure std flows, not Terminal actions.

`Random`, `Env` and `Log` are independent effects outside the broad roots.
Time, Secret and console grants imply none of them. Clock, entropy and
environment observations are nondeterministic. Default handling preserves
requests and trace checks. See [Time And Randomness](19-standard-library.md#13-time-and-randomness).

These substrate contracts do not imply backend availability:

| API module | Standard effect/action owner | Intended substrate |
|---|---|---|
| `std.task` | `Async` and recognized task-execution contracts | Structured start/wait, scoped scheduler handles, single-shot transfer, cancellation, and cleanup |
| `std.command` | `Command` | Sandboxed processes and [managed PTY sessions](19-standard-library.md#145-managed-pty-sessions); no terminal renderer or new effect root |
| `std.terminal` | `Terminal extends FileIO` | Current user terminal, events, scoped modes and output |
| `std.net.tcp` | `Net extends Network` | TCP connect, socket identity, cancellation, timeout metadata |
| `std.stream` | `Stream` | Bounded byte-stream read, write, flush, close, EOF, timeout, and cancellation over typed stream handles |
| `std.tls` | `Tls extends Network` | TLS client session setup, server-name binding, certificate validation, TLS errors |
| `std.fs` | `Fs extends FileIO` | [Region-scoped operations](19-standard-library.md#143-filesystem-lifecycle-and-bounded-operations), including text, copy and traversal via existing actions |
| `std.http.codec` | none | Deterministic wire-level HTTP request/response framing and parsing; no network access |
| `std.codec.text` | none | UTF-8 encode/decode with explicit malformed-input behavior |
| `std.secret` | `Secret` | Opaque secret key/value reads and redaction-safe secret values |
| `std.crypto` | none for public deterministic operations; `Secret::use<K>` for secret-backed operations | Hashes, HMAC/signatures over opaque secrets, digest encoding, constant-time comparison; randomness would need an action |
| `std.browser.protocol` | `Browser extends Network` | Browser session attach/create, protocol transport, event receive, screenshot bytes, and session/origin binding |

Stream operations retain their origin: TCP/TLS under Network, files under FileIO. Trace specs may also target `Stream::read<_>` or `Stream::write<_>` regardless of origin.

`Browser` extends `Network`, so network trace specs and policies cover browser
transport. They can also target attach, send, recv and screenshot individually.
Profiles and sessions are payloads and cannot occur in `<...>` captures.

The source naming convention is:

| Layer | Naming style | Example |
|---|---|---|
| API path | lowercase module/function path | `std.net.tcp.connect(...)` |
| Effect action | `Effect::action`, no `Std` prefix | `Net::tcp_connect<_, _>` |
| Types | uppercase type names | `TcpStream`, `TlsStream`, `WorkspacePath<ReportsRoot>` |

Under standard handling, the tables retain actions in requested/default metadata and residual errors in `![...]`; uncovered actions also escape. Neither case erases authority or makes I/O pure.

| API | Return Type Under Standard Handling | Requested Action | Contract |
|---|---|---|---|
| `std.net.tcp.connect(host: Host, port: Port, options: TcpOptions = DefaultTcpOptions)` | `TcpStream ![Error<NetworkError>]` | `Net::tcp_connect<_, _>` | Connect to the concrete host/port payload under the active network boundary. |
| `std.tls.connect(stream: TcpStream, server_name: Host, config: TlsConfig = DefaultTlsConfig)` | `TlsStream ![Error<TlsError>]` | `Tls::handshake<_>` | Validate the peer/server name; return a precise TLS stream, not an untyped byte handle. |
| `std.stream.read<S ~ ByteStream>(stream: S, max_bytes: usize, timeout: Option<Timeout> = None)` | `StreamRead ![Error<StreamError>]` | `Stream::read<S>` | At most `max_bytes`; partial reads are normal. EOF is a distinct value. |
| `std.stream.read_until_limit<S ~ ByteStream>(stream: S, byte_limit: ByteLimit, timeout: Option<Timeout> = None)` | `bytes ![Error<StreamError>]` | `Stream::read<S>` | Read through EOF with an inclusive byte limit and one whole-operation timeout. Not an HTTP message reader. |
| `std.stream.write_all<S ~ ByteStream>(stream: S, body: bytes, timeout: Option<Timeout> = None)` | `unit ![Error<StreamError>]` | `Stream::write<S>` | Complete only after all bytes are accepted, or fail; an error may follow a partial write. |
| `std.stream.flush<S ~ ByteStream>(stream: S, timeout: Option<Timeout> = None)` | `unit ![Error<StreamError>]` | `Stream::flush<S>` | Flush adapter buffering; not proof of remote receipt or durable storage. |
| `std.stream.close<S ~ ByteStream>(stream: S)` | `unit ![Error<StreamError>]` | `Stream::close<S>` | Close the resource; repeated close is harmless. Aliases observe closure, not a copied connection. |
| `std.fs.path<R ~ Region>(relative: string)` | `Result<WorkspacePath<R>, IOError> ![]` | None | Validate and normalize a [relative path](19-standard-library.md#relative-paths) without lookup or authority grant. |
| `std.fs.root<R ~ Region>()` | `WorkspacePath<R> ![]` | None | Describe the runtime-bound region root; construction does not grant access. |
| `std.fs.relative_name<R ~ Region>(path: WorkspacePath<R>)` | `string ![]` | None | Return the normalized relative name, using `.` for the region root. |
| `std.fs.open<R ~ Region>(path: WorkspacePath<R>, mode: FileMode)` | `FileStream<R> ![Error<IOError>]` | `Fs::open<R>` | Dispatch one typed request. The mode determines the required region read/write grants under the [file open admission rules](19-standard-library.md#file-open-action-handler-matching-and-admission). |
| `std.fs.read_bytes<R ~ Region>(path: WorkspacePath<R>)` | `bytes ![Error<IOError>]` | `Fs::read<R>` | Read file bytes; no implicit text decoding. |
| `std.fs.write_bytes<R ~ Region>(path: WorkspacePath<R>, body: bytes)` | `unit ![Error<IOError>]` | `Fs::write<R>` | Replace contents; failure can leave partial output. No atomicity/durability promise. |
| `std.fs.list<R ~ Region>(path: WorkspacePath<R>)` | `List<WorkspacePath<R>> ![Error<IOError>]` | `Fs::list<R>` | Direct children in ascending UTF-8 byte order of their relative names. |
| `std.fs.stat<R ~ Region>(path: WorkspacePath<R>)` | `FsStat ![Error<IOError>]` | `Fs::stat<R>` | Observe current file metadata; not a promise that a later operation sees the same file. |
| `std.fs.canonicalize<R ~ Region>(path: WorkspacePath<R>)` | `WorkspacePath<R> ![Error<IOError>]` | `Fs::canonicalize<R>` | Resolve an existing path within its region; reject escape. Subsequent operations must recheck access safely. |
| `std.fs.atomic_replace<R ~ Region>(path: WorkspacePath<R>, body: bytes)` | `unit ![Error<IOError>]` | `Fs::atomic_replace<R>` | Replace as one visibility change on supported backends; report unsupported operation rather than silently use a non-atomic write. Crash durability is a separate contract. |
| `std.secret.read<K>(key: SecretKey<K>)` | `SecretValue<K> ![Error<SecretError>]` | `Secret::read<K>` | Return a redaction-safe secret handle, not inspectable bytes. |
| `std.crypto.hmac_sha256<K>(key: SecretValue<K>, body: bytes)` | `Digest ![Error<CryptoError>]` | `Secret::use<K>` | Authorize secret use without exporting key bytes. |

| `std.browser.protocol` API | Return Type Under Standard Handling | Requested Action | Contract |
|---|---|---|---|
| `attach(profile: BrowserProfile)` | `BrowserSession ![Error<BrowserError>]` | `Browser::attach<_>` | Attach under the concrete endpoint/profile policy; the profile is data, not a grant. |
| `create(profile: BrowserProfile)` | `BrowserSession ![Error<BrowserError>]` | `Browser::create<_>` | Create an owned browser session under runtime enforcement. |
| `send(session: BrowserSession, message: BrowserMessage)` | `unit ![Error<BrowserError>]` | `Browser::send<_>` | Send protocol data, not a high-level click/navigation API. Recheck the concrete session and requested operation. |
| `recv(session: BrowserSession)` | `BrowserMessage ![Error<BrowserError>]` | `Browser::recv<_>` | Receive a protocol response/event; obey inherited cancellation and limits. |
| `screenshot(session: BrowserSession)` | `BrowserScreenshot ![Error<BrowserError>]` | `Browser::screenshot<_>` | Return image bytes and format metadata from this session. |
| `close(session: BrowserSession)` | `unit ![Error<BrowserError>]` | `Browser::close<_>` | Release this session; repeated close is harmless. Detaching must not silently terminate an externally owned browser. |

| Browser Support Type | Shape / Meaning |
|---|---|
| `BrowserMessage` | Alias of `std.json.JsonValue`, not a second JSON tree. |
| `BrowserProfile` | Record: `name: string`, `endpoint: Option<std.url.Url>`, `headless: bool`. |
| `BrowserSession` | Opaque live connection; copying a handle does not copy a browser or grant new authority. |
| `BrowserScreenshot` | Record: `content: bytes`, `mime_type: string`, `width: Option<usize>`, `height: Option<usize>`. |
| `BrowserError` | Record: `code: string`, `message: string`; diagnostics must not disclose session secrets. |

Every filesystem operation enforces the concrete region binding and canonical
path containment at execution, including symlinks and rename races. Calling
`canonicalize` first is not a substitute for that enforcement. A static `R`
cannot grant an arbitrary runtime root.

Configuration values, exact/bounded reads, file modes, conditional cleanup and
canonical error identities are specified in
[Managed Resource Lifecycles](19-standard-library.md#14-managed-resource-lifecycles).
Filesystem extensions use the same `Fs extends FileIO` owner; none is a private
untracked host call. Generic stream wrappers retain origin/mode provenance.

`ByteStream` is a standard marker spec, not a concrete stream supertype.
Concrete opaque handles such as `TcpStream`, `TlsStream`, `FileStream<R>`, and
`BrowserStream` satisfy `ByteStream`. This keeps stream APIs generic without
introducing general subtyping:

```etas
impl TcpStream ~ ByteStream;
impl TlsStream ~ ByteStream;
impl FileStream<R ~ Region> ~ ByteStream;
impl BrowserStream ~ ByteStream;
```

Therefore `std.tls.connect(...)` can preserve the precise return type
`TlsStream`, while `std.stream.write_all` and `std.stream.read_until_limit` can
accept it through the spec bound `S ~ ByteStream`.

When code needs a heterogeneous collection of stream handles, it should use an
existential spec object:

```etas
let streams: Array<? ~ ByteStream> = [tcp, tls, file];
```

Calling `std.stream.*` on a value of type `? ~ ByteStream` opens the
existential package for that call. The concrete stream type remains hidden, so
the inferred stream action selector is conservative, for example
`Stream::read<_>` rather than `Stream::read<TlsStream>`.

Filesystem authority should use the same spec mechanism for resource regions.
`WorkspacePath<R>` is indexed by a marker region type, `Region` classifies valid
regions, and relation specs such as `Within<Parent>` express containment
without introducing subtyping:

```etas
spec Region;
spec Within<Parent>;

type ReportsRoot = unit;
type DraftsRoot = unit;

impl ReportsRoot ~ Region;
impl DraftsRoot ~ Region;
impl DraftsRoot ~ Within<ReportsRoot>;

spec ReportsOnly: trace =
    +Fs::read<R ~ Within<ReportsRoot>>;
```

The runtime still records concrete paths in traces and enforces canonical
project-root path checks. The static effect row exposes the region boundary so
trace specs and runtime policies do not depend only on string patterns.

Pure helpers have `![]`; malformed input is ordinary `Result`/decode-state
data, not an implicit host request or an `Error` action.

| API | Return Type | Contract |
|---|---|---|
| `std.http.codec.encode_request(req: HttpWireRequest)` | `Result<bytes, HttpCodecError>` | Validate and encode HTTP/1 wire bytes. Invalid request/header/framing data returns `Err`; never emit it unchecked. |
| `std.http.codec.decode_response_head(input: bytes)` | `Result<HttpWireResponseHead, HttpCodecError>` | Decode a complete header prefix; this convenience API does not return the body offset. |
| `std.http.codec.decode_response_head_incremental(input: bytes, end_of_stream: bool)` | `HttpDecodeStep<HttpWireResponseHead>` | Return a complete head and consumed offset, need more input, or a malformed-input diagnostic. |
| `std.http.codec.decode_response(input: bytes)` | `Result<HttpWireResponse, HttpCodecError>` | Decode one complete ordinary response; reject trailing unconsumed data. |
| `std.http.codec.decode_response_incremental(input: bytes, end_of_stream: bool)` | `HttpDecodeStep<HttpWireResponse>` | Complete according to framing, not merely socket EOF; retain trailing bytes using the consumed offset. |
| `std.http.codec.HttpResponseHeadDecoder::new()` and `decoder.decode(input, end_of_stream)` | `HttpDecodeStep<HttpWireResponseHead>` from `decode` | Retain the header scan position between reads. |
| `std.http.codec.HttpResponseDecoder::new()` and `decoder.decode(input, end_of_stream)` | `HttpDecodeStep<HttpWireResponse>` from `decode` | Retain framing, chunk and trailer progress. Pass the accumulated byte prefix on each retry after `NeedMore`. Use a fresh decoder for the next response. |
| `std.codec.text.utf8_encode(text: string)` | `bytes` | Exact UTF-8 bytes. |
| `std.codec.text.utf8_decode(body: bytes, malformed: MalformedInput)` | `Result<string, TextCodecError>` | `Strict` rejects malformed UTF-8; `Replace` explicitly permits replacement. |
| `std.crypto.sha256(body: bytes)` | `Digest` | Deterministic hashing of public bytes. |
| `std.crypto.constant_time_eq(a: bytes, b: bytes)` | `bool` | Compare public byte values without content-dependent early exit; different lengths may be observed. Physical timing guarantees require backend verification. |

| `std.http.codec` Type | Shape / Meaning |
|---|---|
| `HttpHeader` | Record: `name: string`, `value: string`; duplicate header entries are retained. |
| `HttpWireRequest` | Record: `method: string`, `target: string`, `version: string`, `headers: List<HttpHeader>`, `body: bytes`. |
| `HttpWireResponseHead` | Record: `version: string`, `status: i32`, `reason: string`, `headers: List<HttpHeader>`. |
| `HttpWireResponse` | Record: `head: HttpWireResponseHead`, `body: bytes`. |
| `HttpDecodeStep<T>` | Enum: `NeedMore`, `Complete(T, usize)`, `Malformed(HttpDecodeFailure)`; the `usize` is consumed bytes from the start of this input. |
| `HttpDecodeFailure` | Record: `kind: HttpCodecFailureKind`, `offset: usize`; byte offset in the supplied input. |
| `HttpCodecError` | Coarse convenience-codec error enum: `MalformedMessage`. Detailed incremental failures use `HttpDecodeFailure`. |
| `HttpCodecFailureKind` | Closed failure-kind enum defined below; callers can distinguish incomplete, malformed, unsupported and over-limit input. |

```etas
public enum HttpCodecFailureKind {
    InvalidLineEnding, InvalidStatusLine, InvalidStatusCode, InvalidHeader,
    InvalidContentLength, ConflictingContentLength, ConflictingMessageFraming,
    InvalidChunkSize, InvalidChunkExtension, InvalidChunkTerminator,
    InvalidTrailer, ForbiddenResponseBody, UnsupportedHttpVersion,
    UnsupportedTransferEncoding, UnexpectedEof, LimitExceeded,
}
```

| Decode Boundary | Rule |
|---|---|
| Incomplete input | `NeedMore` only when more bytes could complete the message. At `end_of_stream = true`, incompleteness is `UnexpectedEof`. |
| `Complete(value, consumed)` | Keep `input[consumed, input.len())` for the next message; do not silently discard over-read bytes. |
| Resource bounds | Callers bound accumulated input/header/body sizes; codec allocations obey inherited limits. Repeated whole-prefix decoding does not promise linear cumulative work. |
| HTTP scope | The codec operates on wire values. Request-aware HEAD/CONNECT, upgrades, streaming state and bounded decoder options remain outside this contract. |

`StreamRead` distinguishes ordinary EOF from data and errors:

```etas
enum StreamRead {
    Data(bytes),
    Eof,
}

enum StreamError {
    TimedOut,
    Cancelled,
    Closed,
    Interrupted,
    LimitExceeded,
    UnexpectedEof,
    Busy,
    UnsupportedOperation,
    Host(string),
}
```

| Stream Boundary | Rule |
|---|---|
| Positive-size `read` | `Data` contains `1..max_bytes` bytes; an empty transient read must not masquerade as EOF or cause a busy loop. |
| Zero-size `read` | On a valid open stream, return `Data(empty bytes)` without consuming input; do not probe EOF. |
| EOF | `Eof` is normal completion, not `Error<StreamError>`. |
| Exact byte limit | EOF at exactly the limit succeeds. To distinguish it from oversized input, `read_until_limit` may consume at most one additional byte, then raise `LimitExceeded`. The error does not restore consumed data. |
| Timeout | `None` adds no local timeout but retains inherited deadlines. `Some` bounds the whole call, not each chunk afresh; never reset it on partial progress. |
| Failure / cancellation | Local failures raise the typed error; consumed input or accepted output is not rolled back. Scope cancellation still unwinds the scope: a Cancelled diagnostic cannot make it resumable. Budget errors are delivered outside the exhausted boundary under the [limit outcome rules](04-flows-human-gates-and-protocols.md#1-flow). |
| Concurrent aliases | Same-direction overlap fails Busy; TCP/TLS permit one reader plus one writer, while a shared file cursor does not. Compound operations retain admission until completion. See [stream admission](19-standard-library.md#142-stream-and-transport-values). |
| Closing | Closing a stream wakes pending operations; later reads/writes fail with `Closed`. Resource cleanup must not depend on receiving remote EOF. |
| HTTP keep-alive | `read_until_limit` waits for EOF; use incremental HTTP framing to stop at a complete message on a still-open connection. |

`SecretValue<K>` is opaque and redaction-safe. Pure code cannot reveal or
inspect its bytes. Operations such as HMAC that use secret material are ordinary
std API calls, but they are effectful through `Secret::use<K>`; public
deterministic crypto over non-secret `bytes`, such as hashing or constant-time
comparison, remains pure.

Packages can define effects that extend core roots.

```etas
effect CompanyEmail extends Network {
    action send<A>(account: EmailAccount, draft: EmailDraft) -> Receipt;
}

effect ProjectWorkspace extends FileIO {
    action read<P>(path: Path) -> bytes;
    action write<P>(path: Path, body: bytes) -> unit;
}
```

Package-defined and standard actions follow the same rules for inference,
trace specs, runtime policy, tracing, replay and handler dispatch.

### 1.2 Agentic Runtime Actions

Declaring an agent performs no inference. The standard model operations are:

```etas
effect Agentic {
    action infer<C, O>(prompt: Prompt, schema: Schema<O>) -> O;
    action step<C, O>(conversation: Conversation, schema: Schema<O>) -> StepResult<C, O>;
}
```

| Boundary | Contract |
|---|---|
| `Agentic::create<A>` | Protected construction event; include all field-initialization and Autonomous startup behavior separately. Default handling does not consume nested dependency actions. |
| `Agentic::call<A::method>` | Same-task checked invocation event, not enqueueing; retains instance access, callee/role behavior and caller context. |
| `Agentic::infer<C, O>` | Full controller: model steps, checked tools and further steps until a validated output or failure/limit outcome. |
| `Agentic::step<C, O>` | Exactly one generation, returning `Final(O)`, `CallTools(...)` or `Stopped(...)`; no tool execution, retries or hidden format-repair calls. |
| Identity | `C` is a resolved method; concrete instance/call ids, tool snapshots and accounts are protected context, not dynamic type arguments. |
| Default handling | These boundaries remain requested/default metadata without ordinary escaping obligations. Callee/tool/handler-produced effects and errors still propagate. |
| Authorization | Current grants, trace specs, sandbox, trust, secrecy and budgets apply even to default-handled actions. |
| Analysis | Preserve conservative transitive summaries through tool delegation and erased roles. Action sets do not encode temporal order. |

Inside an executing agent method, `perform infer<O>(...)` has two overloads; infer `O` when omitted:

| Inputs | Prompt |
|---|---|
| `prompt: Prompt` | `prompt` unchanged. |
| `data: T, system: Trusted<string>` | `Prompt::new().system(system).data(data)`, requiring `T ~ PromptEncode`. |

Both lower to `Agentic::infer<C, O>(prompt, schema)` using the active method's checked context and derived `Schema<O>`; handler matching is unchanged. Evaluate arguments once in source order, then build the prompt; preserve encoding effects, errors and provenance. No one-argument data overload or implicit string-to-Trusted conversion.

Context cannot be forged; state dependencies survive empty escaping rows. Mocks cannot manufacture approval or erase child actions. See [controller APIs](19-standard-library.md#4-single-step-agent-interaction).

### 1.3 Parameterized Effects

Etas supports parameterized effects and action references. A parameterized effect is still an effect-system fact, not an ordinary generic value type. The parameter narrows the observable authority scope:

```etas
![Error<ParseError>]
![Memory::read<ProjectMemory.Papers>]
![ProjectWorkspace::write<"reports/**">]
![CompanyEmail::send<WorkAccount>]
```

For memory effects, `R` must be a compiler-resolved persistent memory place:

```text
R =
    MemoryRegionHandle
  | MemoryRegionHandle.StoreField
  | MemoryRegionHandle.StoreField.NestedStoreField
```

The leftmost name must resolve to an immutable top-level resource handle created by a compiler-known standard resource constructor such as `std.memory.region<...>`. Import aliases do not create a new memory identity; they resolve to the same region handle.

```etas
type ProjectMemorySchema = {
    Papers: Store<PaperId, PaperRecord>,
    Drafts: Store<Topic, Draft>,
};

let ProjectMemory =
    std.memory.region<ProjectMemorySchema>(
        stable_id = "project_memory",
        store = "project-main"
    );

flow LoadPaper(id: PaperId) {
    return ProjectMemory.Papers.get(id);
}
```

Under the standard memory handler, the compiler infers:

```text
LoadPaper : PaperId -> Option<PaperRecord> ![Error<StorageError>]
requested/default actions = [Memory::read<ProjectMemory.Papers>]
```

Memory effect coverage is hierarchical:

```text
Memory::read<ProjectMemory> covers Memory::read<ProjectMemory.Papers>
Memory::write<ProjectMemory> covers Memory::write<ProjectMemory.Drafts>

Memory::read<ProjectMemory.Papers> does not cover Memory::read<ProjectMemory.Drafts>
Memory::read<R> does not cover Memory::write<R>
Memory::write<R> does not cover Memory::read<R>
```

Trace specs can choose a broad region or a narrow store without misusing the
residual error row as an authority declaration:

```etas
spec ReadAnyProjectMemory: trace = +Memory::read<ProjectMemory>;
spec ReadOnlyDrafts: trace = +Memory::read<ProjectMemory.Drafts>;
```

Store APIs preserve these requested-action facts even when standard handlers
consume the actions. Actual backend errors remain `Error<StorageError>`:

| API family | Requested / Latent Action |
|---|---|
| `get`, `get_entry`, `contains`, `keys`, `page`, `reconcile` | `Memory::read<R>` |
| `select`, `scan` | Deferred selection retains latent `Memory::read<R>`; collect/prompt materialization executes it. |
| Prepared `commit`, `put`, `insert`, `delete`, `update`, versioned mutations | `Memory::write<R>`; conditional validation is part of that atomic mutation. |
| `clear` or explicit read/modify/write composition | Both read and write; not an atomic transaction. |

Full signatures, preparation, receipt and unknown-outcome rules are in
[Persistent Stores](19-standard-library.md#15-persistent-stores-and-session-publication).
Public summaries preserve both residual errors and requested/latent actions;
ordinary source declarations may continue to infer them.

Libraries and applications may define narrower effects and actions by extending a root effect:

```etas
effect ReadPDF extends FileIO {
    action fetch(citation: Citation) -> Paper;
}

effect GitHub extends Network {
    action issue_create(repo: Repo, title: string, body: Markdown) -> Issue;
}
```

Effect checking uses the extension relation. If a package defines
`StripePayment extends Network`, then a trace spec or runtime policy over
`Network` also covers `StripePayment::charge<A>`, while one over
`StripePayment::charge<A>` remains specific to that payment action instance.

Approval gates use `Approval::request >> Target::action`. They require matching
accepted evidence, not merely an attempted approval. The local permission
expansion and enclosing restrictions follow [Trace Specs](05-type-system-and-errors.md#154-trace-specs).

## 2. Effect Actions And Runtime-Scoped Handlers

### 2.1 Declarations And Tools

```etas
effect Error<E> {
    action raise(error: E) -> never;
}

effect Choice {
    action choose(left: string, right: string) -> string;
}
```

| Construct | Contract |
|---|---|
| `effect E;` | Tag without operations; a tag itself cannot be performed. |
| `effect E { action ...; }` | Tag plus owned action signatures. |
| `impl E { action ...; }` | Add action signatures to that effect, not executable bodies. |
| `perform Choice::choose(a, b)` or `perform choose(a, b)` | Request and record only `Choice::choose`. |
| `tool` | Explicit model-callable source boundary, separate from effect declarations. |
| Handler/default implementation | Supplies action behavior; any actions it performs remain checked. |

`impl` is kind-checked: passive types contain flow methods, agents may add member tools, effects add action signatures. [Tool delegation](03-agents-tools-prompts-memory.md#2-tool) preserves transitive restrictions; only agent methods may directly use `perform infer`.

#### Action Name Resolution

In a `perform` expression or an action arm of `handler { ... }` or `with { ... }`,
the effect qualifier is optional when exactly one visible action declaration
matches the name.

```etas
effect Review {
    action check(draft: string) -> bool;
}

effect Logging {
    action log(message: string) -> unit;
}

flow publish(draft: string) -> unit ![Review::check, Logging::log] {
    perform log("Reviewing draft");
    if perform check(draft) {
        perform log("Approved");
    }
}

flow preview(draft: string) -> unit {
    publish(draft) with {
        check(text) => std.text.len(text) > 20;
        log(message) => std.io.println(message);
    };
}
```

Here `check` resolves to `Review::check` and `log` to `Logging::log` in both
positions. Resolve each occurrence in its own lexical scope, using the
[ordinary visibility rules](02-general-programming-constructs.md#103-import-forms)
for effects. Search actions on effects declared in the current module or
imported into the current file together. A local declaration or explicit import
hides a wildcard import of the same effect name. As with ordinary names, consult
the [implicit prelude](02-general-programming-constructs.md#103-import-forms)
only when this search has no matches. An explicit import of `std.effects.Code`
adds `Code::check` and makes the short form ambiguous.
Count distinct action declarations once across import paths,
aliases and re-exports. Ordinary flows of the same name do not participate.

An absent action is an error. If a second visible effect `Security` also
declares `check`, require `Review::check` or `Security::check` even when their
signatures differ. Argument types, selectors, effect rows and installed
handlers never break ties.

Resolve the full declaration identity before checking the request or arm.
Both spellings preserve selectors, effect inference, traces and dispatch.
For compatibility, `perform infer(...)` remains the [standard inference request](#12-agentic-runtime-actions)
even if a local effect shadows the name `Agentic`. It supplies the agent method
identity and output schema. Qualify a custom action named `infer` when
performing it. Action references in effect rows, trace specs and explicit
injection annotations retain their qualifiers.

### 2.2 Handler Scope

Handlers are dynamically scoped and single-shot, with [lexical captures](20-lexical-capture.md).
Agent calls use caller handlers, not creator handlers; only child tasks add a
capture boundary.

| Arm completion | Value type | Behavior |
|---|---|---|
| `Action(...) => expr;` or `=> { ... expr }` | Action result B | Evaluate the tail once, then implicitly `resume` its value at the suspended `perform`. |
| `resume value;` | Action result B | Explicit resumption; `resume;` supplies unit. |
| `finish value;` | Handled expression's answer R | End that delimited computation with R. |
| `never` path | No value | Abort, propagate failure or transfer to a scheduler; do not append resumption. |

Check each reachable path independently. Only the arm expression/outer block
tail implicitly resumes, not loop iterations or nested flows. Infer its effects
and check B, never R; another branch's explicit completion changes none of this.

| Boundary | Rule |
|---|---|
| Braces | Omit only for one expression (including a variable) or one explicit `resume`/`finish` statement. Bindings, assignments, loops and statement sequences require `{}`; line wrapping is irrelevant. |
| Semicolon | In `=> expr;` it separates arms; inside `{ ... expr; }` it discards the value. |
| Missing tail | Reject normal fallthrough, including `{}` or `{ (); }`; unit resumption requires tail `()`, `resume;` or `resume ();`. Terminating paths need no tail. |
| `never` action | `Error<E>::raise(e) => value;` is invalid, not an implicit `finish`. Use `finish value;` or a non-returning path; no resumable `as k`. |
| `as k` | Implicit/explicit resume consumes the same live continuation. No resumption after transfer or prior consumption. |
| `return` | Rejected at arm level; nested flows keep their own return target. |

[Injection](02-general-programming-constructs.md#72-scoped-injection): `x => e;` matches label x, `_: T => e;` any label of T. Both implicitly resume.

`resume` is a control keyword, not a function value. Resumption reinstalls the
original handler context (deep handling); actions performed by an arm use its
enclosing handlers. `as k` is affine and scope-bound: no copying, serialization,
double resume or detached task. Delayed resumption retains restrictions,
cancellation and budget accounts.

`finish` unwinds the delimited subtree and its pending updates, not prior commits
or unrelated work. See [Concurrency](16-concurrency.md#11-handlers-in-concurrent-scopes).

### 2.3 Handler Values And Default Handling

```etas
let first = handler { Choice::choose(left, right) => left; };
let first_or_finish = handler {
    Choice::choose(left, right) => {
        if left == "" { finish "No available choice"; }
        left
    }
};
```

| Handler type | Meaning |
|---|---|
| `![H]` | Handle H; infer produced effects. |
| `![H for R]` | Also constrain the handled expression's answer type R. |
| `![H => E]` | Bound produced effects by E. |
| `![H => E for R]` | Bound both produced effects and answer type. |

Produced effects default to inference (`_`), not `[]`. Actions fix B; computation
and `finish` constrain R. Handlers are first-class values; `with` accepts a value
or bare arm block. `expr with h` means `handle expr with h`; trailing callable
`with h` handles its body. Module scope permits values, not executed `handle`.

```etas
flow fallback<E, R>(recover: E -> R) -> ![Error<E> for R] {
    return handler {
        Error<E>::raise(error) => finish recover(error);
    };
}
```

Requests remain recorded and select the nearest matching handler, then the
registered default. Resume does not also run that default;
`std.runtime.default(Action, args...)` explicitly selects it without bypassing
checks. Unhandled obligations escape. Default handling retains requested/ordered
evidence and callee/tool errors; `println` still exposes `Error<IOError>`.

### 2.4 Handler Composition

Both operators build Handler values without installing them.

| Form | Meaning when installed |
|---|---|
| `h1 ~> h2` | For evaluated values: `e with (h1 ~> h2)` equals `(e with h1) with h2`. Left is inner; arm requests reach outer layers, never inner ones. Preserve delimiters, `finish` targets and deep resumption. |
| `h1 + h2` | Merge single-layer arms into one delimiter. Arm requests go outside it, not to sibling arms; no left/right override. |

| Rule | Contract |
|---|---|
| Construction | Operands once, left to right in the current environment; install nothing/run no arms. Failure skips later operands without rolling back completed effects. |
| Application | Evaluate H before e, outside H's new scope; factory actions need enclosing handlers. Then install H and evaluate e. Trailing callable H runs after parameter binding, before body entry. |
| Factory nesting | `(e with make1()) with make2()` runs make2 first, then make1 under it. `e with (make1() ~> make2())` runs 1,2 outside both. Rewriting needs effect/capture/order proof or already bound values. |
| Syntax | `+` binds tighter than `~>`, then `with` (all left); only `with` installs. `(e with h)?` captures errors of the handled computation; `e with h?` requires `h?` to be a Handler. |
| Layers | `~>` keeps ordered layers; grouping adds none. `+` requires proved single-layer operands (literal, merge or checked factory). Reject nested/unknown shape, never implicitly flatten. |
| Conflicts | Normalize action identities/selectors, payload patterns and injection sugar. Single literals/merges reject duplicate or ambiguous coverage, including unproved disjointness; identical bodies do not excuse duplicates. No source/operand-order winner. |
| Injection priority | Within a layer, exact name precedes the same type's fallback; duplicate name/type keys or type fallbacks conflict. Nearest matching layer wins, even over outer exact names. |
| Contracts | Preserve layer coverage/behavior/captures through factories/imports/containers. Check each B independently; reject incompatible answer constraints, infer unresolved R when installed. Affinity, owners, budgets and authority remain checked. |

For one layer h, Hh is fully covered requests and Ph its arm-effect upper bound.
Factory effects are separate:

```text
F_h(E)          = (E - Hh) union Ph
F_(h1 ~> h2)(E) = F_h2(F_h1(E))
F_(h1 + h2)(E)  = (E - (H1 union H2)) union P1 union P2
escaping(e with H) = escaping(evaluate H) union F_H(escaping(e))
```

Handler type syntax is unchanged. Rows cannot encode layer order/prove merges;
retain checked structure, requested actions and traces, not just their union.

## 3. Command Sandboxing

Use `std.command` for command values, sandbox profiles and operations.
Re-exports preserve the identities in `std.host.command` and `std.host.sandbox`.
The effect remains `std.effects.Command`. Its authority includes child processes,
filesystem, network and environment access. `run`, `start` and `start_pty` require profiles; omitted wrapper profiles use restrictive `DefaultCommandSandbox`. Profiles are std values, not keywords/grants. Unsandboxed execution is administrative, not normal Etas source.

```text
SandboxProfile = {
  cwd: Path,
  read: Array<PathPattern>,
  write: Array<PathPattern>,
  network: AccessMode,
  secrets: AccessMode,
  timeout: Duration
}

DefaultCommandSandbox : SandboxProfile
```

| Command Boundary | Rule |
|---|---|
| Selection | `<S>` identifies a static profile, not a runtime handle. Unknown profiles use `_`; runtime checks concrete payloads. |
| PTY admission | Pipe `start<S>` and `start_pty<S>` require separate permission. PTY operations retain owner/origin profile plus current restrictions; handles grant nothing. |
| Reconnection | `reconnect<S>` and `reconnect_pty<S>` take an ID and explicit sandbox. Each requires its own permission. Check session, live owner scope, original profile and current restrictions before returning an alias. Session restart or owner release ends eligibility. |
| Provenance | Both PTY acquisition actions use the sandbox argument as selector. The recovered handle carries the original sandbox through aliases. Keep the requested action when a handler discharges it. |
| Handling | Scoped handlers precede defaults. Requested/trace facts survive handling; default facts mark fallback. PTY retains `Error<PtyError>`; handling never bypasses authority, cancellation or budgets. |
| Tools / containment | Tool boundaries retain requested actions. Sandbox descendants too: denying the PTY entry does not prevent an allowed program allocating its own terminal. |

API and lifecycle contracts: [Managed PTY Sessions](19-standard-library.md#145-managed-pty-sessions).

## 4. Flow Type Syntax

Callable types use `I -> O ![E]`; multiple inputs use `(A, B) -> O`.
An omitted local row is inferred. There is no separate function construct.

### 4.1 Effect Row Polymorphism

`effect E` binds a row parameter, not an ordinary value type. Rows can combine
fixed entries and parameters, and handlers remove fully handled obligations
from instantiated rows.

```etas
flow twice<T, effect E>(f: () -> T ![E]) -> (T, T) ![E] {
    return (f(), f());
}
```

Instantiation preserves the callback's latent effects, requested actions,
captures and scope restrictions. Explicit rows remain upper bounds, not grants.

## 5. Effects And Determinism

| Class | Behavior |
|---|---|
| `Deterministic` | Depends only on explicit inputs and deterministic computation. |
| `NonDeterministic` | May observe/change external state, infer, read time/randomness, ask a human, depend on scheduling or call behavior with these properties. |

Composition takes the maximum under `Deterministic < NonDeterministic`.
An agent's nominal identity alone does not determine the class. Model inference
is non-deterministic even when default handling leaves an empty escaping row.

Receiver mutation, captured state, state versions and non-suspension are separate
facts. `![]` does not prove purity, memoizability or safe concurrency.
Passive `var self` requires checked transitive non-suspension; active updating
calls can suspend while retaining exclusive pending state. Neither ordinary
local writeback nor captured-var assignment implicitly performs `Memory::write`.

## 6. Declaration Defaults

| Construct | Omitted effect boundary |
|---|---|
| Flow (including main), agent method, lambda | Infer escaping effects independently of result type; check any row as an upper bound. |
| Tool | Body plus model-hidden parameter resolution must fit the empty model boundary unless an explicit row or positive trace constraint supplies it. |
| External primitive | Requires explicit signature/behavior metadata. |
| Agent declaration | Declares state/configuration; construction and methods have separate behavior. Model-call authority comes only from checked listed tools. |

Exports preserve inferred or explicit contracts for callers. Default handling
cannot hide requested actions at a tool or authority boundary.
Declared default expressions request nothing; [`@inject`](02-general-programming-constructs.md#72-scoped-injection)
adds conditional binding actions, not unconditional full-argument arrow effects.

## 7. Anonymous Flows And Latent Effects

Creating a flow value does not run its body. Calling it makes its latent
effects immediate. Returning/storing/composing it preserves its effect row,
requested behavior, captures and lifetimes. Collections of callbacks must
unify compatible rows; `join` includes branch effects. Type abstraction cannot
discard these obligations or grant execution authority.

## 8. Inference Rules

Effect inference computes an upper bound over effects that may occur during execution.

| Construct | Inferred effect |
|---|---|
| Pure expression | `{}`; constructing a record is pure only when its evaluated initializers are pure. |
| Record/agent construction | Supplied values, then omitted fields in declaration order, recursing into nested records. Include nested injection/handler behavior; pure declared defaults add no actions. Active construction also retains `Agentic::create<A>` and startup summaries. |
| Record-value update `base { fields }` | Base, then replacements in source order; retain requested/trace/capture behavior. No implicit default/provider, mutation or agent action. |
| Stored-field access | Receiver-expression effects only; never re-request an injected field. Agent privacy/access rules still apply. |
| Named flow/method call | Supplied arguments, omitted-parameter resolution, then body; explicit values suppress their providers. Preserve binding/requested/trace summaries separately from the full-argument arrow. |
| Etas tool call | Same source-call rule; model invocation always resolves hidden parameters and checks the combined model boundary. |
| Runtime-provided primitive call | Declared effect metadata |
| Agent call | Callee body/tool effects and requested actions, including inference. Preserve instance identity, read/write use, captures and suspension separately; effect rows alone cannot prove exclusive access. |
| Typed memory read | Request `Memory::read<R>`; standard handling retains `Error<StorageError>` rather than hiding failure. |
| Typed memory write | Request `Memory::write<R>`; standard handling retains storage errors/outcome data and the operation reference. |
| Support flow call such as `approve(...)` | Callee effect set, usually `Approval::request` |
| Branch / `match` | Union of branch effects |
| `for` / `while` | Iterable/condition and body effects, plus boundary errors from any resource annotation |
| `join([...])` | Union of branch effects plus `Error<TaskError>` and `Error<BudgetExceeded>` under the [combinator rules](16-concurrency.md#4-type-and-effect-rules) |
| `retry` | Retried body effects, plus boundary errors from any resource annotation |
| <code>A &#124; B</code> | Union of composed stage effects; result is a `flow` |
| `x ~> Stage` | Stage summary; agent stages include requested actions from their method bodies, usually `Agentic::infer<Agent::method, O>` |
| <code>x ~&gt; (A &#124; B)</code> | Effect set of the composed flow |
| `@limits(bounds)` on a declaration, loop, retry, or block | Preserve the computation's effects and requested actions; add `Error<BudgetExceeded>` when the budget may be exhausted. Local bound expressions must be deterministic, non-suspending and action-free. Bounded-prefix `for` completion alone does not add this error. |
| `perform E::action_name(...)` or its [short form](#action-name-resolution) | Action reference `E::action_name` or `E::action_name<_>` unless a static selector is known, plus its root coverage |
| `e?` | Effects of `e` minus the captured `Error<E>`, result type becomes `Result<T, E>` |
| Handler `h1 ~> h2` / `h1 + h2` | Operand evaluation effects now; preserve ordered/merged latent summaries under section 2.4. |
| `expr with h` / `handle expr with h` | Evaluate h, then apply its layered transfer to expr's effects; see section 2.4. |

Binding follows ordinary action handling; for omitted parameters M:

```text
call(f, supplied, M) = evaluate supplied ; resolve M in declaration order ; body
escaping(call) = effects of that sequence after scoped handling
requested(call) includes provider/handler actions
trace(call) retains their execution order
```

Construction resolves omitted fields recursively before publication. Uncovered
demands escape, even for zero-defaultable types: no fallback. Provider effects,
requested actions, determinism, suspension, captures and resource use propagate;
a pure body does not imply pure binding. Later reads do not resolve again.

## 9. Checking Rules

An explicit row must cover inferred escaping effects under the tag/selector
coverage relation. Trace constraints and runtime authority independently
restrict requested behavior. Static rejection versus exact dynamic checks is
defined in [Safety Contracts](14-safety-analysis-static-dynamic.md).

## 10. Execution And Recovery

All actual actions, including handler-produced operations, obey active authority,
trace, approval, sandbox and budget checks before protected execution.
Model requests must also belong to the checked tool surface.

| Operation | Meaning |
|---|---|
| Recompute | Execute again only with evidence of equivalent deterministic behavior. |
| Replay | Reuse a valid recorded result without repeating its action. |
| Resample | Deliberately execute again as a new outcome/branch. |
| Deduplicate | Reconcile an external write using its stable operation/idempotency contract. |

External reads may change, model results may differ and completed writes are
not rolled back. Recovery must not blindly repeat non-idempotent actions.
Reused approval must still match the input, request and validity constraints;
changing a draft can invalidate its prior approval.

## 11. Boundary Violations

No denied operation executes. Repair, a handler fallback or approval routing
may change the continuation, never the authority boundary.

| Runtime event | Default behavior | Recoverability |
|---|---|---|
| Agent requests a tool outside its declared tool set | Do not execute. Return structured `ToolDenied` feedback to the agent. | May allow bounded repair if runtime policy permits. |
| Agent requests a declared tool whose effect is outside the active run's effect boundary | Do not execute. Raise `EffectBoundaryViolation`. | Fatal for the run or deployment boundary; not a model retry. |
| Tool or action effect is not covered by the active boundary | Do not execute. Raise `EffectBoundaryViolation`. | Handler may fall back, but cannot grant authority. |
| Runtime policy denies the operation | Do not execute. Raise or return `PolicyDenied`. | If runtime policy declares an override path, request approval; otherwise fail. |
| Approval is required but missing | Pause and perform/request `Approval::request`. | Approved resumes; rejected returns structured denial or raises `HumanRejected`. |
| Command or tool attempts sandbox escape | Sandbox denies before side effect. Raise `SandboxViolation`. | Usually fatal; retry only if the next attempt changes arguments within the sandbox. |
| Tool timeout or transient host failure | Raise tool error. | `retry` may apply because this is failure, not authority escalation. |
| Tool implementation performs an undeclared effect | Treat as runtime integrity failure. Abort and mark tool binding invalid. | Fatal until the tool declaration or implementation is fixed. |

A handler may return a fallback or perform an independently allowed action.
It cannot mutate grants, sandbox profiles, tool surfaces, accepted approval
evidence or remaining budgets. Tool feedback and retries remain bounded.
May-action summaries describe possible behavior; traces describe what occurred.
