# Standard Library

The [five layers](01-overview.md#4-language-and-library-boundaries) distinguish
API contracts from implementation status. Read `std.fs.open(...)` as a module
call, `Type::new()` as an associated function and `value.method()` as a method.
Owner generics may be inferred. Opaque types require controlled construction.
See [implicit imports](02-general-programming-constructs.md#103-import-forms)
and [scope boundaries](#16-scope-boundaries).

| Modules | API contracts |
|---|---|
| `std.text`, `std.text.unicode`, `std.char` | [Text](#1-strings-and-text-apis), [builders](#113-incremental-text-and-byte-builders), [columns](#114-display-columns) |
| `std.codec.text`, `std.codec.hex`, `std.codec.base64`, `std.bytes` | [Codecs](#110-character-properties-and-encoding), [bytes and byte order](#98-bytes) |
| `std.task`, `std.task.scheduler`, `std.task.channel` | [Tasks](#2-task-and-scheduling-apis), [combinators](16-concurrency.md#3-standard-combinators), [channels](16-concurrency.md#118-scoped-message-channels) |
| `std.json`, `std.math`, `std.option`, `std.result` | [JSON](#3-json-values), [numbers](#5-numeric-helpers), [optional values and results](#12-option-and-result-apis) |
| `std.agent`, `std.agent.conversation`, `std.agent.provider`, `std.tool` | [Steps and tools](#4-single-step-agent-interaction), [provider data](#provider-data), [lifecycle](#45-active-agent-contracts) |
| `std.agent.prompt`, `std.agent.schema`, `std.agent.message` | [Prompts](03-agents-tools-prompts-memory.md#4-prompt-values), [messages](03-agents-tools-prompts-memory.md#3-messages-and-conversations) |
| `std.url`, `std.env`, `std.log`, `std.test` | [URLs](#61-urls), [environment and logging](#62-environment-and-logging), [tests](#63-tests) |
| `std.runtime.trace`, `std.security.declassify` | [Virtual stages](#7-virtual-trace-stages), [sanitization and release](#8-sanitization-and-declassification) |
| `std.collections` | [Containers](#9-collections-and-key-contracts), [iteration](#10-iteration-and-effectful-consumption), [algorithms](#11-generic-sequence-algorithms) |
| `std.runtime.time`, `std.time`, `std.random` | [Clocks, dates and randomness](#13-time-and-randomness) |
| `std.io`, `std.terminal`, `std.command` | [Console](03-agents-tools-prompts-memory.md#24-standard-io), [terminal](#146-current-terminal-sessions), [processes and PTYs](#145-managed-processes-and-ptys), [sandbox](06-effect-system-and-inference.md#3-command-sandboxing) |
| `std.ui`, `std.host.clipboard` | [Native UI](#148-native-ui): windows, events, frames, text and platform integration |
| `std.net.tcp`, `std.tls`, `std.http.codec`, `std.secret`, `std.crypto`, `std.browser.protocol` | [Standard actions and wire APIs](06-effect-system-and-inference.md#11-minimal-standard-actions) |
| `std.resource`, `std.fs`, `std.stream` | [Cleanup](#14-managed-resource-lifecycles), [files](#143-filesystem-lifecycle-and-bounded-operations), [pull sources](#144-effectful-pull-sources) |
| `std.memory`, `std.agent.session` | [Stores](#15-persistent-stores-and-session-publication), [sessions](#154-session-history-and-context-publication), [encoding](#155-storage-encoding-and-query-contracts) |
| `std.compiler` | [Optional reflection extension](18-reflection-and-checked-code-generation.md#61-standard-library-surface) |

## 1. Strings And Text APIs

### 1.1 Modules And Value Semantics

Strings are immutable UTF-8 values and may share storage. A `char` holds one
Unicode scalar. Section 1 uses ordinary effect inference, no new keywords,
implicit mutation, authority actions or I/O. Omitted rows mean `![]`.
API names belong to the indicated module.

### 1.2 Positions And Ranges

| Position / Range | Contract |
|---|---|
| `len`, search, `char_indices`, `grapheme_indices` | UTF-8 byte offsets |
| `char_get`, `char_slice` / `grapheme_slice` | Scalar / grapheme ordinals |
| [Indices](02-general-programming-constructs.md#21-numeric-conversion-and-indexing) | `I ~ Index`. Reject negative or unrepresentable positions. No implicit conversion. |
| `Range<I>` | Normalize `[i, j)` to `i..j` and `(i, j]` to `(i + 1)..(j + 1)` with checked arithmetic. Allow in-bounds empty intervals. |
| Byte slice | Both endpoints must delimit scalars. For U+00E9 only 0 and 2 qualify. |
| Invalid range | Never clamp, round or reverse. Optional access returns `None`, checked access raises `Error<TextError>`. |

Use explicit APIs. Strings lack direct indexing and range syntax.

### 1.3 Length And Traversal

| `std.text` API | Return Type | Behavior |
|---|---|---|
| `len(s: string)` | `usize` | Byte length in constant time |
| `char_count(s: string)` | `usize` | Scalar count by scanning |
| `is_empty(s: string)` | `bool` | Zero length in constant time |
| `is_ascii(s: string)` | `bool` | All ASCII, including empty input |
| `chars(s: string)` | `Iter<char>` | Scalars in source order |
| `char_indices(s: string)` | `Iter<(usize, char)>` | Start offset and scalar |
| `lines(s: string)` | `Iter<string>` | Split at LF or CRLF, omitting terminators |

Text uses ordinary finite lazy `Iter` values with independent cursors.
`lines` preserves internal empty lines and bare CR. Empty input or a final
terminator contributes no extra line.

### 1.4 Search And Matching

| `std.text` API | Return Type | Behavior |
|---|---|---|
| `contains(s: string, pattern: string)`, `starts_with(s: string, pattern: string)`, `ends_with(s: string, pattern: string)` | `bool` | Anywhere, prefix, suffix |
| `find(s: string, pattern: string)`, `rfind(s: string, pattern: string)` | `Option<usize>` | First / last match start |
| `find_from<I ~ Index>(s: string, pattern: string, start: I)` | `Option<usize> ![Error<TextError>]` | First original offset at or after the checked byte boundary |
| `find_all(s: string, pattern: string)` | `Iter<(usize, usize)>` | Non-overlapping half-open byte intervals, in ascending order |
| `count(s: string, pattern: string)` | `usize` | Number of matches using the `find_all` rule |

Search, split and replacement match exact bytes without regex, locale,
normalization or folding. Empty patterns match each scalar boundary once,
including 0 and length (one match on empty input).

### 1.5 Splitting

| `std.text` API | Return Type | Behavior |
|---|---|---|
| `split(s: string, separator: string)` | `Array<string>` | Eager split preserving empty segments |
| `split_iter(s: string, separator: string)` | `Iter<string>` | Lazy equivalent |
| `split_once(s: string, separator: string)`, `rsplit_once(s: string, separator: string)` | `Option<(string, string)>` | Omit first / last separator. Absent gives `None`. |
| `splitn(s: string, separator: string, n: usize)` | `Array<string>` | At most `n` segments, last holds remainder |
| `split_whitespace(s: string)` | `Iter<string>` | Split on Unicode White_Space runs, omitting empties |

Exact splits use nonoverlapping matches. `split("", ",") = [""]` and
`split("ab", "") = ["", "a", "b", ""]`. For `splitn`, 0 gives `[]`, 1 gives `[s]`.

### 1.6 Access And Slicing

| `std.text` API | Return Type | Behavior |
|---|---|---|
| `char_get<I ~ Index>(s: string, index: I)` | `Option<char>` | Scalar at ordinal |
| `byte_slice<I ~ Index>(s: string, range: Range<I>)` | `string ![Error<TextError>]` | Checked UTF-8 byte interval |
| `char_slice<I ~ Index>(s: string, range: Range<I>)` | `string ![Error<TextError>]` | Checked scalar interval |
| `get_byte_slice<I ~ Index>(s: string, range: Range<I>)` | `Option<string>` | Optional form of `byte_slice` |
| `get_char_slice<I ~ Index>(s: string, range: Range<I>)` | `Option<string>` | Optional form of `char_slice` |
| `is_char_boundary<I ~ Index>(s: string, index: I)` | `bool` | Valid scalar boundary at byte offset |

The end position admits an empty slice but no element access.

### 1.7 Conversion, Editing, And Assembly

| `std.text` API | Return Type | Behavior |
|---|---|---|
| `trim(s: string)`, `trim_start(s: string)`, `trim_end(s: string)` | `string` | Remove Unicode White_Space from the indicated ends |
| `strip_prefix(s: string, pattern: string)`, `strip_suffix(s: string, pattern: string)` | `Option<string>` | Remove one matching prefix/suffix; `None` if absent |
| `lowercase(s: string)`, `uppercase(s: string)` | `string` | Unicode default case conversion, independent of locale |
| `ascii_lowercase(s: string)`, `ascii_uppercase(s: string)` | `string` | Convert ASCII letters only; preserve other scalars |
| `eq_ignore_ascii_case(s: string, other: string)` | `bool` | Equality ignoring only ASCII letter case |
| `replace(s: string, pattern: string, replacement: string)` | `string` | Replace all non-overlapping matches |
| `replace_n(s: string, pattern: string, replacement: string, n: usize)` | `string` | Replace the first `n` non-overlapping matches; zero leaves input unchanged |
| `replace_range<I ~ Index>(s: string, range: Range<I>, replacement: string)` | `string ![Error<TextError>]` | Replace a checked byte interval |
| `concat(parts: Array<string>)` | `string` | Concatenate all parts in order |
| `join(parts: Array<string>, separator: string)` | `string` | Insert the separator between adjacent parts |
| `repeat(s: string, n: usize)` | `string ![Error<TextError>]` | Repeat the string; check output-length arithmetic overflow |
| `pad_start(s: string, width: usize, fill: char)`, `pad_end(s: string, width: usize, fill: char)` | `string` | Pad to a minimum scalar count; never truncate |
| `reverse_chars(s: string)` | `string` | Reverse scalar order, not grapheme order |

Empty ranges insert and empty replacements delete. `replace("ab", "", "-")`
gives `"-a-b-"`. Empty concat/join and zero repeat yield `""`. Repeating
empty text may skip iteration. Case conversion can change lengths.
`reverse_chars` can split clusters.

### 1.8 Parsing And Formatting

Each N names concrete flows such as `parse_i32`.

| `std.text` API Family | Return Type | Behavior |
|---|---|---|
| `parse_N(s: string)`, for `N = i8, i16, i32, i64, i128, isize, u8, u16, u32, u64, u128, usize, f32, f64` | `Result<N, TextError>` | Decimal, optional sign (unsigned rejects minus). Floats allow fractions and exponents. |
| `from_N(value: N)`, for the same numeric types | `string` | Locale-independent numeric representation |
| `parse_bool(s: string)` | `Result<bool, TextError>` | Accept exactly `"true"` or `"false"` |
| `from_bool(value: bool)` | `string` | Produce `"true"` or `"false"` |
| `from_char(value: char)` | `string` | String containing exactly that scalar |
| `format(template: string, args: Array<string>)` | `Result<string, TextError>` | Positional substitution using already-rendered string arguments |

Parse the entire untrimmed string independent of locale. Toolchain-stable
rendering round-trips finite floats. `format` permits repeated zero-based
`{0}`, escaped `{{`/`}}` and unused arguments. Bad syntax or missing indices
give `Err(InvalidFormat)`. No `ToString`, evaluation, reflection, implicit
callbacks or interpolation syntax.

### 1.9 Unicode Operations

| `std.text.unicode` API | Return Type | Behavior |
|---|---|---|
| `graphemes(s: string)` | `Iter<string>` | Extended grapheme clusters in source order |
| `grapheme_indices(s: string)` | `Iter<(usize, string)>` | Each cluster paired with its starting byte position |
| `grapheme_count(s: string)` | `usize` | Number of extended grapheme clusters |
| `grapheme_slice<I ~ Index>(s: string, range: Range<I>)` | `string ![Error<TextError>]` | Checked grapheme interval |
| `reverse_graphemes(s: string)` | `string` | Concatenate the input clusters in reverse order |
| `normalize(s: string, form: Normalization)` | `string` | Apply NFC, NFD, NFKC, or NFKD |
| `is_normalized(s: string, form: Normalization)` | `bool` | Test the selected normalization form |
| `casefold(s: string)` | `string` | Unicode default full case folding, without implicit normalization |

Release metadata pins [UAX #29](https://www.unicode.org/reports/tr29/) clusters,
[UAX #15](https://www.unicode.org/reports/tr15/) normalization and Unicode data.
Equality stays byte-exact. Transformed offsets refer to transformed text.

### 1.10 Character Properties And Encoding

| `std.char` API | Result | Pinned Unicode rule |
|---|---|---|
| `c.is_whitespace()`, `c.is_alphabetic()` | `bool` | White_Space / Alphabetic |
| `c.is_alphanumeric()` | `bool` | Alphabetic or Number |
| `c.is_control()`, `c.is_ascii_digit()` | `bool` | Cc / ASCII 0–9 |
| `c.to_u32()` | `u32` | Scalar value |
| `char::from_u32(value: u32)` | `Option<char>` | Reject surrogates and values above U+10FFFF |

[`std.codec.text`](06-effect-system-and-inference.md#11-minimal-standard-actions)
exports `utf8_encode(s: string) -> bytes` and
`utf8_decode(body: bytes, malformed: MalformedInput) -> Result<string, TextCodecError>`.
Malformed input requires explicit rejection or U+FFFD replacement.

`std.codec.hex` and `std.codec.base64` each expose `encode(value: bytes) -> string`,
`decode(text: string) -> Result<bytes, DecodeError>` and a local enum
`DecodeError { InvalidInput }`. Base64 also exposes `encode_url` and `decode_url`
with the same signatures.

| Form | Encode and accept |
|---|---|
| Hex | Two lowercase digits per byte. Decode either case. No prefix. |
| Base64 | RFC 4648 standard alphabet with exact `=` padding. |
| URL-safe Base64 | Substitute `-` and `_` for `+` and `/`. Forbid padding. |

Empty input maps to empty output. Reject whitespace, wrong alphabets,
invalid lengths or padding and nonzero unused bits. Check lengths before
allocation. Never return partial data.

### 1.11 Errors And Performance

`std.text.TextError` is an enum with payload-free variants.

| Failure | Variant |
|---|---|
| Index / interval / endpoint inside a scalar | `InvalidIndex` / `InvalidRange` / `NotCharBoundary` |
| Numeric syntax / overflow / format | `ParseFailure` / `NumericOverflow` / `InvalidFormat` |
| Repeat length overflow | `LengthOverflow` |

Misses and optional access failures yield `None`. Postfix `?` captures
`Error<TextError>` into `Result`. Parsing and formatting return results
directly. Allocation faults and resource limits retain execution semantics.
Never wrap lengths or truncate on failure.

```etas
let piece: Result<string, TextError> = std.text.byte_slice("Etas", [1, 3))?;
let number: Result<i32, TextError> = std.text.parse_i32("42");
```

| Operation | Performance Contract |
|---|---|
| Scalar/grapheme count or ordinal lookup | May scan input. Repeated `char_get` can be quadratic. |
| Sequential scalar traversal | Linear in input bytes. |
| `concat`, `join` | Checked assembly linear in part count plus output bytes. |
| Lazy text iterators | May allocate per segment, never the entire result array. |
| Slices / trims / split segments | Optional sharing may retain source storage. |

### 1.12 Example

```etas
import std.text as text;
import std.text.TextError;

flow NormalizeTags(input: string) -> string {
    var tags: Array<string> = [];

    for part in text.split_iter(input, ",") {
        let tag = text.lowercase(text.trim(part));
        if !text.is_empty(tag) {
            tags = tags.push(tag);
        }
    }

    return text.join(tags, " | ");
}

flow Prefix(input: string) -> Result<string, TextError> {
    return text.char_slice(input, [0, 3))?;
}
```

### 1.13 Incremental Text And Byte Builders

`std.text.TextBuilder` and `std.bytes.BytesBuilder` are opaque values. Below,
`B` denotes the builder and `V` its output (`string` / `bytes` respectively).

| API | Result | Contract |
|---|---|---|
| `B::new()` | `B` | Empty |
| `append(part: V)` | `unit` | Append unchanged, without conversion or formatting |
| `append_char(value: char)` | `unit` | Append scalar as UTF-8 to `TextBuilder` |
| `push(value: u8)` | `unit` | Append one byte to `BytesBuilder` |
| `len_bytes()`, `is_empty()` | `usize`, `bool` | Constant time |
| `clear()` | `unit` | Empty this binding |
| `build()` | `V` | Immutable snapshot without consuming or clearing |

Mutators use non-suspending `var self` on a direct local `var`. Check lengths
before commit on return. Unwind exposes no partial update. Copies preserve
snapshots, with sharing or copy-on-write allowed. A linear append history
costs O(part count + appended bytes), excluding retained snapshot storage
and builds, each of which may copy the full output.

```etas
var output = std.text.TextBuilder::new();
output.append("Result: ");
output.append("accepted");
let text = output.build();
```

### 1.14 Display Columns

Measure single-line plain text using pinned Unicode data (§1.9), independent
of ANSI, fonts and terminal state.

| `std.text` Type | Contract |
|---|---|
| `ColumnWidth` / `ColumnBias` | Enums `One, Two` / `Before, After`. |
| `WidthPolicy` | Record `{ ambiguous: ColumnWidth, emoji: ColumnWidth }` with defaults `One`, `Two` in `DefaultWidthPolicy`. |
| `DisplayError` | Enum `ControlCharacter`, `InvalidColumns`, `InvalidTabWidth`, `LengthOverflow`. |

Each flow has a final `policy: WidthPolicy = DefaultWidthPolicy` parameter
and returns `Result<T, DisplayError>`.

| `std.text` API | `T` | Contract |
|---|---|---|
| `display_width(text: string)` | `usize` | Wide Chinese characters occupy two columns. Combining sequences retain base width. Emoji use policy per cluster. |
| `truncate_columns(text: string, max_columns: usize)` | `string` | Longest fitting whole-cluster prefix without ellipsis or padding. |
| `slice_columns(text: string, start: usize, end: usize)` | `string` | Require `start <= end <= width`. Keep whole clusters in `[start, end)` without padding. |
| `column_to_byte(text: string, column: usize, bias: ColumnBias)` | `usize` | Require `column <= width`. Before/After selects preceding/following cluster boundary, earliest/latest on zero-width ties. |
| `expand_tabs(text: string, tab_width: usize, start_column: usize = 0)` | `string` | Require positive width. Expand Tab with spaces to the next absolute tab stop. |

Reject Cc controls and line/paragraph separators. Only `expand_tabs` accepts Tab.
Skip normalization and check column and length arithmetic. Traversal time is
linear in the combined input and output size in bytes. Measurement, clipping
and hit-testing share one policy. Rendering may vary because
[UAX #11](https://www.unicode.org/reports/tr11/) alone cannot determine terminal width.

## 2. Task And Scheduling APIs

See [standard combinators](16-concurrency.md#3-standard-combinators) for
`TaskError`, budgets, failure delivery and cancellation, and
[scheduling](16-concurrency.md#111-handler-based-scheduling) for continuation transfer.

### 2.1 Standard Types And Actions

| Type / Context | Contract |
|---|---|
| `std.task.Task<T, E>` | Inferred result/effect row; preserve owner, requested/trace facts and determinism across imports/helpers. |
| Repeated `await` | Same completed result, no re-execution; handles shareable within their lifetime. |
| `std.task.scheduler.SchedulerHandle` | Opaque live run, not reusable implementation data; owner inferred, not string-selected. |
| Lifetime | No escape through aggregates/closures or model/checkpoint serialization. |
| Managed scope | Entry/combinators supply one; run creates a nested owner and passes its handle. |

The standard control effect is owned by `std.task.Async`:

```etas
module std.task;

effect Async {
    action yield() -> unit;
    action await<T, effect E>(task: Task<T, E>) -> T;
}
```

Async requires a managed scope, not a new authority root or I/O permission. Aliases preserve action identity. An arm omitting type arguments handles the generic action and must work for every matched instantiation.

### 2.2 Public Operations

| API | Result | Required Contract |
|---|---|---|
| `std.task.run(body, implementation = DefaultScheduler)` | Callback result `R` | Fresh policy/queue state; install handlers, call body(scheduler), join children and clean up. Owned tasks, continuations, scheduler or capturing handlers cannot escape in R. |
| `std.task.start<T, effect E>(job: () -> T ![E])` | `Task<T, E>` | Schedule owned child without waiting; preserve effects, requested/trace facts and inherited context. |
| `std.task.await<T, effect E>(task: Task<T, E>)` | `T` | Perform Async::await; deliver result/failure without blocking the scheduler thread. |
| `scheduler.requeue(k, value)` | `never` | Consume owned live continuation, attach its action-result-typed value, enqueue runnable work and transfer out of this arm. |
| `scheduler.park(task, k)` | `never` | Consume matching await continuation; atomically register completion, delivering result/failure/cancellation without lost wakeups. |
| `std.task.scheduler.handlers(scheduler: SchedulerHandle)` | `![Async => []]` | Pure construction of scope-bound yield/await adapter; application uses checked transfer and the handle's policy. |

| Transfer Rule | Requirement |
|---|---|
| Recognition | run/start are compiler-known; requeue/park registered transfers. Naming ordinary flows alike grants no special behavior. |
| Identity | Preserve task identity/authority/owner; yield normally requeues (). |
| Parking | Atomic completion/registration for pending AND completed tasks; waiting is not readiness. |
| `never` | Transfer to scheduler, not process abort or unit-valued queue insertion; no arm continuation. |
| Validation | Check owner/continuation/result before transfer; invariant failure unwinds rather than drops it. |
| Implementation | Scheduler selects work; run creates handles. No new keyword/spawn syntax/live global singleton. |

### 2.3 Effects, Errors, And Default Handling

Default handlers cover ordinary task use; business code need not handle
`Async` manually.

| Case | Effect / Failure Rule |
|---|---|
| start / await | Start contributes E/full job summary immediately, even unawaited; await preserves failures, never invents T. |
| Handling | Remove covered Async actions, not child effects/actions; retain default metadata. |
| Typed errors | No catch-all/generated union; ? captures one residual Error type. |
| Unhandled failure | Inherited handlers may recover; otherwise cancel siblings, clean up and propagate the original error. |
| Delivery | Restore task/handler context and correct value type; catching I/O errors cannot clear cancellation. |
| Custom handler | Changes policy, not lifetime/authority/budgets/tracing/cleanup. |
| Waiting | Nonblocking completion or managed offload; start alone cannot make host I/O asynchronous or forge completion. |

See the [complete scheduling example](16-concurrency.md#116-complete-example)
for `as k`, `start`, `await`, and handler transfer used together.

### 2.4 Scheduler Spec And Default Value

Scheduler is a behavioral spec for reusable value implementations, not live scheduler handles; local state may evolve through var self:

```etas
module std.task.scheduler;

public type ReadyTask = {
    id: u64,
    enqueue_order: u64,
}

public spec Scheduler {
    flow select(var self, ready: Array<ReadyTask>) -> usize ![];
}

public type FifoScheduler = {};

impl FifoScheduler ~ Scheduler {
    flow select(var self, ready: Array<ReadyTask>) -> usize ![] {
        return 0;
    }
}

public let DefaultScheduler = FifoScheduler {};
```

| Scheduler Contract | Requirement |
|---|---|
| `ReadyTask` | Copyable run-local id/order metadata, not a task/continuation/grant. |
| `select` input / result | Nonempty oldest-first snapshot, fresh order on each enqueue; return its index. Local state may retain value counters/configuration, not continuations. |
| Checked behavior | Deterministic, non-suspending, empty escaping/requested summaries; ![] or unchecked annotations alone do not suffice. Preserve evidence across generics/imports; unknown behavior fails proof. |
| Updates | Receiver exclusivity and execution budgets apply. |

The `std.task` implementation imports `DefaultScheduler`, `Scheduler`, and
`SchedulerHandle` from `std.task.scheduler`. Its public call shape is:

```text
run<R, effect E>(
    body: SchedulerHandle -> R ![E],
    implementation: ? ~ Scheduler = DefaultScheduler
) -> R
```

This uses an object-safe existential and ordinary [default parameters](02-general-programming-constructs.md#41-default-and-injected-parameters), not subtyping/default generic arguments. Callers need no default import; pass an imported custom implementation positionally or by name, never a live handle. Infer residual effects after Async handling; retain all child summaries.

| Run Isolation | Rule |
|---|---|
| State | Fresh value copy and queue/waits; no mutation of supplied value/other runs or live state in globals/across runs. |
| Construction / sharing | Ordinary configuration flows; workers/drivers may share, logical owners/queues may not. |
| Combinators / nested run | Inherit policy; nested run creates a new instance, defaulting to DefaultScheduler. |

### 2.5 Standard Handlers And Runtime Responsibilities

The standard handler adapter is expressible in Etas:

```etas
import std.task.Async;

public flow handlers(scope: SchedulerHandle) -> ![Async => []] {
    return handler {
        Async::yield() as k => {
            scope.requeue(k, ());
        }

        Async::await(job) as k => {
            scope.park(job, k);
        }
    };
}
```

The adapter owns completion/cancellation/lost-wakeup handling; implementations select ready work. Inner handlers may use checked transfers, not detach, forge results or bypass ownership. Captured handles prevent adapter escape.

| Dispatch Event | Required Behavior |
|---|---|
| Entry | Resolve/copy implementation before callback. |
| New / yielded / woken task | Enqueue, snapshot, select, checked live dispatch. |
| Completion/cancellation race | Refresh readiness; never resume dead tasks. |
| Invalid selection | Unwind scope, no arbitrary fallback. |
| Waiting / closing | No ready work: park, not busy-yield. On close drain/cancel before releasing handlers/continuations. |
| Default FIFO | Select zero, enqueue tail; cooperative fairness, not preemption/latency bound. |
| Custom policy | Ready order/state only, not OS scheduling/drivers/protected rules. |

## 3. JSON Values

All `std.json` APIs have `![]`. Failures are explicit `Err` values.

### 3.1 Shared Values

```etas
module std.json;

public enum JsonValue {
    Null,
    Bool(bool),
    Number(f64),
    String(string),
    Array(Array<JsonValue>),
    Object(Map<string, JsonValue>),
}

public enum JsonError {
    InvalidJson(string),
}
```

Values are immutable and directly constructible and matchable. JSON preserves
array order. Object key order is immaterial. Duplicate keys keep the last value.

| API | Result | Contract |
|---|---|---|
| `std.json.parse(text: string)` | `Result<JsonValue, JsonError>` | One complete value with optional surrounding JSON whitespace. Reject malformed input, trailing data and numbers outside finite `f64` range. Numbers may round. |
| `std.json.stringify(value: JsonValue)` | `Result<string, JsonError>` | Reject non-finite numbers. No canonical key order or preservation of whitespace or number spelling. |

| `JsonValue` method | Result | Contract |
|---|---|---|
| `get(key: string)`, `get(index: usize)` | `Option<JsonValue>` | Object key or zero-based array index. Wrong kind or absence gives `None`. Null gives `Some(JsonValue::Null)`. |
| `is_null()`, `as_bool()`, `as_number()`, `as_string()` | `bool`, `Option<bool>`, `Option<f64>`, `Option<string>` | Test null or project the matching variant without coercion. |
| `as_array()`, `as_object()` | `Option<Array<JsonValue>>`, `Option<Map<string, JsonValue>>` | Return the matching container or `None`. |

### 3.2 Bounded Parsing And Exact Integers

`JsonView` is an opaque immutable slice of validated JSON. It retains number
tokens for exact reads before any `f64` conversion. The following types
and flows belong to `std.json`.

| Type | Definition |
|---|---|
| `JsonLimits` | Record `{ max_bytes: usize, max_depth: usize, max_values: usize }` |
| `JsonStep` | Enum `Field(string), Index(usize)` |
| `JsonFailureKind` | Enum `Syntax, LimitExceeded, Missing, TypeMismatch, OutOfRange` |
| `JsonFailure` | Record `{ kind: JsonFailureKind, path: Array<JsonStep>, offset: Option<usize> }` |

Below, `R<T>` abbreviates `Result<T, JsonFailure>`.

| Flow | Result | Contract |
|---|---|---|
| `parse_limited(text: string, limits: JsonLimits)` | `R<JsonValue>` | Same values as `parse` within limits. |
| `view(text: string, limits: JsonLimits)` | `R<JsonView>` | Validate the entire input under the same limits. Check number syntax now and numeric range on conversion. |
| `from_i64(value: i64)`, `from_u64(value: u64)` | `JsonView` | Emit exact decimal integers without quotes. |
| `from_value(value: JsonValue)` | `R<JsonView>` | Use `stringify` rules. Rounded digits cannot be recovered. |
| `array(items: Array<JsonView>)`, `object(fields: Map<string, JsonView>)` | `JsonView` | Compose fragments without numeric conversion. Escape keys as JSON strings. |

Bounds are inclusive. Count all input bytes including whitespace before
parsing. Depth counts open containers (scalar 0, empty array 1). Count
each value including containers and overwritten fields, excluding keys.
Check before descending or allocating the next value. Exceeding any bound
gives `LimitExceeded`. Never return a partial result.

| `JsonView` method | Result | Contract |
|---|---|---|
| `text()` | `string` | Complete value without surrounding whitespace. Preserve its tokens. |
| `get(key: string)`, `get(index: usize)` | `R<JsonView>` | Last matching field or zero-based element. Absent gives `Missing`. Null is a present value. |
| `is_null()`, `as_bool()`, `as_number()`, `as_string()` | `bool`, `R<bool>`, `R<f64>`, `R<string>` | Test null or read the corresponding scalar. |
| `as_i64()`, `as_u64()` | `R<i64>`, `R<u64>` | Read integer tokens directly. Reject fractions and exponents as `TypeMismatch`, overflow or a minus sign on unsigned input as `OutOfRange`. |

Malformed input gives `Syntax`, wrong kinds give `TypeMismatch`, and numeric
overflow gives `OutOfRange`. Paths run from the root (`[]`) through the
failing step, including missing keys or indices. Syntax errors use the
deepest known path. Offsets count UTF-8 bytes from the original input
starting at zero. Use `None` when no source position exists.

### 3.3 Typed Codecs

`JsonCodec<T>` is a record with pure callbacks
`write: (T) -> R<JsonView> ![]` and `read: (JsonView) -> R<T> ![]`.

| Flow | Result | Contract |
|---|---|---|
| `encode<T>(value: T, codec: JsonCodec<T>)` | `R<string>` | Call `write` once and return the fragment's text. |
| `decode<T>(text: string, limits: JsonLimits, codec: JsonCodec<T>)` | `R<T>` | Call `read` once only after `view` succeeds. |

Propagate failures with their paths. Codecs choose representations and
missing or unknown field policies. Check callbacks for deterministic,
non-suspending behavior without mutable captures or requested actions,
even handled ones. Codecs grant no authority or trusted provenance.

## 4. Single-Step Agent Interaction

### 4.1 Purpose And Ownership

`Agentic::step<C, O>` performs one generation without executing tools, retrying or repairing output. The full `Agentic::infer<C, O>` controller combines step, checked tool invocation and conversation assembly.

`std.agent` exports the wrapper and transparent protocol types below, reusing `Conversation`, `Prompt`, compiler-derived `Schema<O>` and standard JSON. `std.tool.reference/invoke` use the same types. Bound member tools retain protected receivers that `ToolRef` fields cannot forge. These are std APIs, not keywords.

### 4.2 Transparent Types

```etas
module std.agent;

import std.json.JsonValue;

public type StepResult<C, O> = {
    turn: AssistantTurn,
    decision: StepDecision<C, O>,
    usage: Option<Usage>,
}

public enum StepDecision<C, O> {
    Final(O),
    CallTools(Array<ToolCall<C>>),
    Stopped(StopReason),
}

public type AssistantTurn = {
    request_id: Option<string>,
    content: Array<MessageContent>,
    provider_data: Map<string, JsonValue>,
}

public enum MessageContent {
    Text(string),
    Value(JsonValue),
}

public type ToolRef = {
    id: string,
    revision: string,
}

public type ToolCall<C> = {
    id: string,
    tool: ToolRef,
    args: JsonValue,
}

public type ToolResult<C> = {
    call_id: string,
    result: Result<JsonValue, StepDiagnostic>,
}

public enum StopReason {
    Truncated,
    Refused(string),
    InvalidOutput(StepDiagnostic),
    InvalidToolCall(StepDiagnostic),
}

public type StepDiagnostic = {
    code: string,
    message: string,
    path: Option<string>,
}

public type Usage = {
    input_tokens: Option<u64>,
    output_tokens: Option<u64>,
    cost: Option<{ micros: u128, currency: string }>,
}
```

| Protocol Value | Required Meaning / Validation |
|---|---|
| `C` | Checked method identity/revision/tool surface and upper-bound summary; not a string, grant or certification of transparent records. |
| `ToolRef` | Reflection-compatible package/module/item id and revision; construction/editing neither registers tools nor grants authority. |
| Resolution | step resolves against C; unknown names yield Stopped(InvalidToolCall). invoke rechecks arguments/authority even for caller-built records. |
| `AssistantTurn` | Protocol turn, not Message<T> provenance. Requests exist only in StepDecision::CallTools. |
| `provider_data` | Public continuation data, not host-only objects; cannot override profile/tools/policy/budget. |
| Content | Text/JSON does not imply complete multimodal support. |
| Final / CallTools | Produced Final passes Schema<O>; CallTools contains nonempty unexecuted requests, never a simultaneous final answer. Reject empty batches/invalid transitions. Caller records prove no model execution. |
| Invalid output | Stopped, without hidden repair. |
| `StepDiagnostic` | Stable code, diagnostic message, optional schema/argument path; do not branch on messages. |
| Usage | Unknown is not zero; preserve cost and conservatively enforce parent limits. Caller-built usage is not execution evidence. |

#### Provider data

`std.agent.provider` defines shared records for model adapters.

| Record | Fields |
|---|---|
| `ProviderCall` | `id: string, name: string, args: JsonValue` |
| `ProviderMessage` | `role: string, content: string, calls: Array<ProviderCall>, tool_call_id: Option<string>, provider_data: Map<string, JsonValue>` |
| `ProviderTool` | `name: string, schema: JsonValue` |
| `ProviderRequest` | `model: string, messages: Array<ProviderMessage>, tools: Array<ProviderTool>, choice: string, schema: Option<JsonValue>, max_tokens: Option<u64>` |
| `ProviderResponse` | `text: string, value: Option<JsonValue>, calls: Array<ProviderCall>, provider_data: Map<string, JsonValue>, id: Option<string>, input_tokens: Option<u64>, output_tokens: Option<u64>, stop: string, reason: string` |

Preserve integer counts exactly. Adapters own wire formats and vendor
selection. Adding a provider requires no standard enum change. The host
controls authorized routes, credentials and accounting. Constructing records
cannot select a privileged route or certify a tool call.

### 4.3 Public APIs

Results are not implicit ![] bounds; section 4.4 preserves inferred errors/behavior.

| API | Return Type | Contract |
|---|---|---|
| `perform infer<O>(prompt: Prompt)` | `O` | Agent-method API; compiler supplies checked identity and schema. |
| `perform infer<O>(data: T, system: Trusted<string>)` | `O` | Infer `T ~ PromptEncode`; build system/data channels and request the same action. Both overloads infer O when omitted; see [inference rules](06-effect-system-and-inference.md#12-agentic-runtime-actions). |
| `std.agent.step<C, O>(conversation: Conversation, schema: Schema<O>)` | `StepResult<C, O>` | One Agentic::step in current context with this output schema; no tools/repair calls. |
| `std.tool.reference(tool)` | `ToolRef` | Pure description of resolved Etas/imported native tool and revision; no flow/raw-name substitute. |
| `std.tool.invoke<C>(call: ToolCall<C>)` | `ToolResult<C>` | Resolve/check tool, dispatch Etas body/declared primitive, validate/encode result and correlate call_id. |
| `std.agent.conversation.from_prompt(prompt: Prompt)` | `Conversation` | Pure in-memory construction preserving channels/trust; no persistent-history I/O. |
| `std.agent.conversation.append_step<C, O>(conversation: Conversation, step: StepResult<C, O>)` | `Result<Conversation, StepDiagnostic>` | Pure new conversation with full turn/requests/provider metadata; validate transition, execute nothing. |
| `std.agent.conversation.append_results<C>(conversation: Conversation, results: Array<ToolResult<C>>)` | `Result<Conversation, StepDiagnostic>` | Pure new conversation with one result per pending call; reject missing/duplicate/foreign ids or invalid order. Not proof of tool execution. |

Infer O from schema/expected type; C comes from the active method or handled inference request, including handlers defined in ordinary flows. Naming C or constructing protocol data cannot obtain its identity/tools/context.

Before provider access validate the next conversation state, including pending results. History/metadata are data, not trust, approval or usage evidence. Append CallTools before results; correlate ids and assemble the entire pending set once in provider-required order, irrespective of supplied array order. Final/Stopped have no result slots. Mock ToolResults are caller feedback, never execution evidence.

### 4.4 Effects, Execution Checks, And Failures

Default step handling retains requested/default Agentic::step facts and NonDeterministic behavior. Inherit model/tool configuration, trace specs, policy, limits, cancellation and replay; conversation/schema/records grant none of these.

Checked invocation proceeds in this order:

| Phase | Contract |
|---|---|
| Admission | Before providers, check C's tool/revision/authority/trace/cancellation; reject stale/forbidden/out-of-surface calls. |
| Model arguments | Decode declared visible schema, not caller claims; reject injected keys. |
| Binding | Caller handlers plus invocation restrictions/budgets; fill defaults/injections in declaration order. Provider/handler behavior counts against tool boundary, without hidden privilege. |
| Validation | Effective types, exact authority/approval, sandbox/limits, then receiver access. Injected identities are data, not proof. |
| Execution | After binding/validation, dispatch and validate/encode output. Separate provider actions from tool execution. |

Source calls may override injection under normal rules; model invoke cannot. Non-schema providers retain scope/capture/secret checks. Binding failures prevent body entry without provider rollback. Boundary diagnostics may become Err(StepDiagnostic), not a blanket catch of provider/body Error<E>. Stopped is a model outcome, not transport/cancellation/budget/policy failure. ? captures one Error family; `result` on `ToolResult` is already a `Result`.

`invoke<C>` conservatively unions exposed tools' binding/body effects, requested actions,
determinism, captures and temporal summaries. Selection narrows the actual call,
not its authority. Default `infer`/`step` handling cannot hide these obligations;
receiving a model request is not evidence of tool execution or approval.

Correlate request/call ids, tool revision and execution context. Repetition needs checked replay/deduplication or an uncertain-outcome report, not implicit permission to rerun non-idempotent effects or an exactly-once promise. Multi-call turns retain normal dependency/order/resource checks before parallelism.

### 4.5 Active Agent Contracts

`std.agent` exports these specs; the prelude re-exports `Active` and
`Autonomous`. Their runtime contracts are compiler-recognized, not privileges
obtained by declaring similarly named specs.

```etas
public spec Active;
public spec Autonomous ~ Active {
    flow main(var self) -> unit;
}
```

| Contract | Behavior |
|---|---|
| `Active` | Evidence generated for nominal agent types only; preserved through role entailment and existential erasure. |
| `Autonomous` | Explicit opt-in to one structured `main` task after initialization; retain its access/effects in startup summaries. Owner exit cancels/joins it; no restart. |
| `A { fields }` | `Agentic::create<A>`; complete supplied/defaulted/injected fields before Autonomous startup. No implicit child defaults. Fresh children belong here; existing references do not. |
| `a.method(args)` | Same-task checked invocation, recorded as default-handled `Agentic::call<A::method>`; no mailbox, implicit future or conflicting-call queue. |
| `std.task.start/await` | Explicit task concurrency and completion; preserve instance-access summaries. |
| Member tool dispatch | Bind an immutable state copy at the model/step boundary, not live receiver access. Calls through stored agent references still require access checks. |

[`@inject`](02-general-programming-constructs.md#72-scoped-injection) uses prelude
`Inject<T>::get(name: string) -> T` or an explicit action. Fields resolve at
construction, omitted parameters at calls. Name/type arms are ordinary handler
sugar; no default provider, registry, cache or grant is implied.

A long-running updating `main` excludes other readers/writers, not just updates.
Instance access, scope bounds, supervision and explicit shared-state services follow
[Agent Semantics](03-agents-tools-prompts-memory.md#1-agent) and
[Concurrency](16-concurrency.md#117-agent-instance-access).

## 5. Numeric Helpers

### 5.1 Signatures And Numeric Evidence

Section 5.2 specifies the numeric edge cases for these signatures.

```etas
module std.math;

@std.role("std.math.Number")
public spec Number;
```

| `std.math` API | Return Type | Contract |
|---|---|---|
| `abs<T ~ Number>(value: T)` | `T ![]` | Magnitude at the original numeric width; signed-minimum overflow is a checked arithmetic fault. |
| `min<T ~ Number>(left: T, right: T)` | `T ![]` | Smaller operand under the numeric/NaN/signed-zero rules in section 5.2. |
| `max<T ~ Number>(left: T, right: T)` | `T ![]` | Larger operand under the same rules. |

| Numeric Evidence | Rule |
|---|---|
| Ownership | Source-declared compiler-known spec; preserve evidence across imports and checked-code restoration as for `Index`. |
| Admitted types | Primitive signed/unsigned integer widths, `isize`, `usize`, `f32`, `f64`. User declarations cannot extend this primitive family. |
| Generic operations | Same-type comparisons and supported binary arithmetic. Narrower operations need their own primitive evidence; `Number` does not make unsigned unary negation valid. |
| Operands/results | Same concrete type and width; normal literal inference, explicit numeric conversions. |
| Nominal wrappers | Use declared conversion or their own helper; strings, bools, collections and unconstrained generics do not satisfy `Number`. |
| Arity | `min`/`max` are binary. Iterator reductions in section 10 define empty-input behavior separately. |

### 5.2 Results And Edge Cases

`abs` returns the magnitude. Unsigned input is returned unchanged. For a signed
integer minimum, its positive magnitude does not fit the result type, so the
operation raises the existing checked arithmetic-overflow execution fault.
It follows the same failure mechanism as overflowing integer negation.
It neither wraps nor saturates. The empty Effect row describes the absence of
observable authority actions, following ordinary checked arithmetic.

Floating-point `abs` clears the sign bit at the input width. Both signed zeros
produce positive zero, negative infinity produces positive infinity, and a NaN
retains its payload and remaining encoding bits.

Integer `min` and `max` use numeric order and return one of their inputs.
Floating-point results follow these deterministic selection rules.

| Inputs | `min` | `max` |
| --- | --- | --- |
| Distinct ordered values, including infinities | Smaller operand | Larger operand |
| Equal values other than opposite signed zeros | Left operand | Left operand |
| Negative zero and positive zero, in either order | Negative zero | Positive zero |
| Exactly one NaN | The other operand | The other operand |
| Two NaNs | Left operand, preserving its encoding | Left operand, preserving its encoding |

The selected operand is returned at its original width. Selection does not
round through `f64` or canonicalize a selected NaN payload. Implementations
share the numeric rules across constant evaluation and runtime execution.
Ordinary Etas bodies own selection and branching. Checked primitive arithmetic
and float bit classification use declared primitive bindings where required.

### 5.3 Integer Arithmetic

`std.math.Integer ~ Number` and `std.math.Float ~ Number` are resolved
standard numeric specs. `Integer` admits the primitive integer families;
`Float` admits only `f32`/`f64`. They do not authorize user-defined primitive
representations. All APIs below have `![]`; checked failures are Result data.

```etas
public enum ArithmeticError {
    Overflow,
    DivisionByZero,
    InvalidShift,
}

public enum MathError {
    InvalidBounds,
}
```

| `std.math` API | Result | Contract |
|---|---|---|
| `min_value<I ~ Integer>()`, `max_value<I ~ Integer>()` | `I` | Representable bounds at the selected width; unsigned minimum is zero. |
| `bit_width<I ~ Integer>()` | `u32` | Width of `I`; pointer-sized widths follow the checked target profile. |
| `checked_add<I ~ Integer>(a: I, b: I)`, `checked_sub<I ~ Integer>(a: I, b: I)`, `checked_mul<I ~ Integer>(a: I, b: I)` | `Result<I, ArithmeticError>` | Exact integer result or `Err(Overflow)`; no narrowing or wrap. |
| `checked_div<I ~ Integer>(a: I, b: I)`, `checked_rem<I ~ Integer>(a: I, b: I)` | `Result<I, ArithmeticError>` | Quotient truncates toward zero; remainder has the dividend's sign. Zero divisor fails. Signed minimum divided by -1 overflows; its remainder is zero. |
| `checked_abs<I ~ Integer>(value: I)` | `Result<I, ArithmeticError>` | Unsigned identity; signed-minimum magnitude fails. |
| `checked_pow<I ~ Integer>(base: I, exponent: u32)` | `Result<I, ArithmeticError>` | Nonnegative integer power; exponent zero returns one, including `0^0`; overflow fails. |
| `div_euclid<I ~ Integer>(a: I, b: I)`, `rem_euclid<I ~ Integer>(a: I, b: I)` | `Result<I, ArithmeticError>` | `a = q*b + r`, `0 <= r < abs(b)` mathematically; reject zero divisor or unrepresentable result. |
| `wrapping_add<I ~ Integer>(a: I, b: I)`, `wrapping_sub<I ~ Integer>(a: I, b: I)`, `wrapping_mul<I ~ Integer>(a: I, b: I)` | `I` | Arithmetic modulo `2^width`; interpret signed results as two's complement. |
| `saturating_add<I ~ Integer>(a: I, b: I)`, `saturating_sub<I ~ Integer>(a: I, b: I)`, `saturating_mul<I ~ Integer>(a: I, b: I)` | `I` | Clamp the exact mathematical result to `I`'s bounds. |
| `checked_shl<I ~ Integer>(value: I, count: u32)`, `checked_shr<I ~ Integer>(value: I, count: u32)` | `Result<I, ArithmeticError>` | Reject `count >= width`. Left shift drops high bits; signed right shift extends the sign, unsigned right shift inserts zeros. This checks shift count, not multiplication overflow. |
| `rotate_left<I ~ Integer>(value: I, count: u32)`, `rotate_right<I ~ Integer>(value: I, count: u32)` | `I` | Rotate the fixed-width bit representation by `count % width`. |
| `count_ones<I ~ Integer>(value: I)`, `leading_zeros<I ~ Integer>(value: I)`, `trailing_zeros<I ~ Integer>(value: I)` | `u32` | Count in the fixed-width representation; zero has `width` leading/trailing zeros. |
| `clamp<T ~ Number>(value: T, lower: T, upper: T)` | `Result<T, MathError>` | Reject reversed bounds or any NaN input; otherwise return the value or the appropriate bound. |

### 5.4 Floating-Point Operations

These `std.math` APIs preserve `F ~ Float` and have `![]`. They do not
convert through a different public width or read the host's ambient rounding mode.

| API | Result | Contract |
|---|---|---|
| `is_nan<F ~ Float>(x: F)`, `is_finite<F ~ Float>(x: F)`, `is_infinite<F ~ Float>(x: F)`, `is_normal<F ~ Float>(x: F)`, `is_sign_negative<F ~ Float>(x: F)` | `bool` | Classify the encoding; normal excludes zero, subnormal, infinity and NaN. Sign testing includes signed zero/NaN. |
| `floor<F ~ Float>(x: F)`, `ceil<F ~ Float>(x: F)`, `trunc<F ~ Float>(x: F)`, `round<F ~ Float>(x: F)` | `F` | Toward -infinity / +infinity / zero / nearest with ties to even. Remain floating values, not implicit integer conversions. |
| `sqrt<F ~ Float>(x: F)` | `F` | Square root; negative nonzero input produces NaN; preserve signed zero. |
| `exp<F ~ Float>(x: F)`, `exp2<F ~ Float>(x: F)`, `ln<F ~ Float>(x: F)`, `log2<F ~ Float>(x: F)`, `log10<F ~ Float>(x: F)` | `F` | Natural/base-2 exponentials and natural/base-2/base-10 logarithms. Log zero is -infinity; negative input is NaN. |
| `sin<F ~ Float>(x: F)`, `cos<F ~ Float>(x: F)`, `tan<F ~ Float>(x: F)`, `asin<F ~ Float>(x: F)`, `acos<F ~ Float>(x: F)`, `atan<F ~ Float>(x: F)` | `F` | Radians; asin/acos outside [-1, 1] and trig of infinity produce NaN. |
| `atan2<F ~ Float>(y: F, x: F)` | `F` | Quadrant-aware angle in [-pi, pi], including signed-zero quadrants. |
| `pow<F ~ Float>(base: F, exponent: F)` | `F` | Real power: negative finite base with noninteger finite exponent is NaN; integer exponent parity controls its sign. |
| `hypot<F ~ Float>(x: F, y: F)` | `F` | Nonnegative Euclidean magnitude; avoid intermediate square overflow when the result is representable. Infinity dominates NaN. |
| `copysign<F ~ Float>(magnitude: F, sign: F)` | `F` | Copy only the sign bit, preserving magnitude/payload bits. |
| `total_cmp<F ~ Float>(a: F, b: F)` | `i32` | The bit-total `Order` rule in section 9.2, not numeric `min`/`max` selection. |
| `pi<F ~ Float>()`, `tau<F ~ Float>()`, `e<F ~ Float>()`, `epsilon<F ~ Float>()` | `F` | Width-specific constants; epsilon is the gap from one to the next larger representable value. |

| Floating Boundary | Rule |
|---|---|
| Ordinary domain failure | NaN, not an `Error` action; overflow yields signed infinity and underflow retains subnormals/signed zero. |
| Nonfinite rounding | floor/ceil/trunc/round preserve infinity, NaN and signed zero; no integer-range fault. |
| Power exceptions | `x^0 = 1`, `1^y = 1`, including NaN operands in those positions. For signed zero/infinity with finite nonzero exponent, odd integer exponents retain the negative sign; exponent sign selects zero versus infinity. |
| Infinite exponent | For magnitude below/above one, positive infinity exponent gives zero/infinity and negative infinity reverses them; magnitude one gives one. Other NaN cases produce NaN. |
| Reproducibility | The numeric compatibility profile pins algorithm/version, rounding and documented error bounds. Constant evaluation and runtime use the same profile; changing it invalidates numerical replay/cache assumptions. |
| Accuracy | sqrt, rounding and constants are correctly rounded at the selected width. Transcendentals must publish per-operation accuracy bounds and pass profile conformance tests; no unspecified host-libm substitution. |
| Scope | Big integers, decimal financial arithmetic, complex numbers and locale formatting remain separate library designs. |


## 6. Application Utilities

### 6.1 URLs

`std.url` operates on ASCII hierarchical URIs under RFC 3986. All calls are pure
and return `Result<T, UrlError>` for the success type shown, except `to_string`
and `percent_encode` which return `string` directly. `Url` is a validated absolute
value. `std.host.url.Url` re-exports the same type. `UrlError` distinguishes
`InvalidSyntax`, `InvalidPort`, `InvalidEscape` and `InvalidUtf8`.

| API | Success | Rule |
|---|---|---|
| `parse(text: string)` | `Url` | Require a scheme. Validate authority, decimal port in 0..65535 and escapes. Reject whitespace, controls and backslashes. |
| `url.to_string()` | `string` | Round-trip all components, including empty vs absent query and fragment. |
| `resolve(base: Url, reference: string)` | `Url` | Resolve a URI reference per RFC 3986 §5.2, including authority replacement and literal dot-segment removal before decoding. |
| `join(base: Url, segment: string)` | `Url` | Append one encoded UTF-8 path segment with a separating slash. Reject empty, `.` and `..`. Clear query and fragment. |
| `url.query_pairs()` | `Array<(string, Option<string>)>` | Absent gives `[]`. An empty query gives `[("", None)]`. Otherwise split on `&` then first `=` before decoding. Keep order, duplicates and missing vs empty values. |
| `url.with_query(pairs: Array<(string, Option<string>)>)` | `Url` | Replace query with encoded pairs in order. Omit `=` for None. An empty array removes the query. |
| `percent_encode(text: string)`, `percent_decode(text: string)` | `string` | Encode UTF-8 bytes outside the unreserved set as uppercase `%HH`. Decode once, accepting either hex case. Require valid UTF-8. A literal `+` stays plus on decode. |

No DNS, network access or destination approval follows from construction.
Recheck the resolved destination on each request.

### 6.2 Environment And Logging

Under standard handling each flow retains its requested action and exposes
`![Error<IOError>]`. Actions take the same parameters without defaults and
return the same types. Names, values and fields are runtime payloads.

| API | Result | Action |
|---|---|---|
| `std.env.get(name: string)` | `Option<string>` | `Env::get` |
| `std.env.platform()` | `Platform` | `Env::platform` |
| `std.log.emit(level: Level, message: string, fields: Map<string, string> = Map::new())` | `unit` | `Log::emit` |

`std.env.Platform` has `os: string` and `arch: string` for the execution target.
Empty names or names containing NUL or `=` raise `InvalidInput`.
Check the host's per-name grant before lookup.
Only an authorized missing variable gives None. Denial raises `PermissionDenied`,
malformed text `InvalidUtf8`. Secret bindings remain accessible only via
`std.secret`. Replay needs a protected recorded observation, never a fresh read.

`std.log.Level` has `Debug`, `Info`, `Warn` and `Error` in ascending severity.
Check sink permission before level filtering. Emit one structured record or
succeed without delivery below the threshold. Sink failures propagate.
Preserve trust and release restrictions. Trace metadata excludes raw payloads
by default. Application logging cannot create, suppress or replace audit events.

### 6.3 Tests

`@test` marks a top-level, non-generic, zero-argument flow returning `unit`.
Reject other placements and signatures. [Test targets](15-package-management.md#133-library-and-executable-boundaries)
run each selected flow in a fresh structured scope with its own checked effects,
normal authority, budgets and cleanup. Report success only after cleanup.
An escaping failure, cancellation or exhaustion of the test's own scope
fails the test. It may still check a child scope's delivered failure.

| `std.test` API | Result | Failure condition |
|---|---|---|
| `assert_true(condition: bool)` | `unit ![Error<TestFailure>]` | False |
| `assert_eq<T ~ Eq>(actual: T, expected: T)` | `unit ![Error<TestFailure>]` | Unequal by standard equality |
| `fail(message: string)` | `never ![Error<TestFailure>]` | Always |

`std.test.TestFailure` is a record with `message: string`. Evaluate each argument once.
Report the test identity and failure site without dumping private values.

## 7. Virtual Trace Stages

| `std.runtime.trace` API / Value | Type | Contract |
|---|---|---|
| `VirtualStages(stages: Array<TraceLabel>)` | `TraceLabel ![]` | Construct an immutable composite label; execute no stage or host request. |
| `Logical` | `TraceLabel` | Existing logical-stage label. |

| Trace-Label Rule | Requirement |
|---|---|
| Tree shape | Preserve order, duplicates and nesting. Empty/single-element inputs still construct composite nodes. |
| Storage | Opaque nominal type; a private pure binding validates identities and allocates the tree. Checkpoint encoding preserves it. |
| Annotation references | `@trace(VirtualStages([Researcher, Critic]))` resolves callable references to identity/revision/provenance labels. Import aliases preserve identity; unresolved/non-callable references are errors. |
| Ordinary calls | Require actual `TraceLabel` values; annotation elaboration is not general implicit conversion. |
| Evidence | Labels describe a plan, not proof of inference, approval or tool execution. Actual physical actions/usage are recorded separately. |
| Fusion / replay | Preserve source-stage mapping and physical invocation identities. Display strings cannot replace checked identities. |

## 8. Sanitization And Declassification

### 8.1 Typed Strategies And Signatures

`std.security.declassify` exports privately represented strategy types:

| Type | Compiler-recognized `std.role` |
|---|---|
| `SanitizationStrategy<T, U>` | `std.security.declassify.SanitizationStrategy` |
| `DeclassificationStrategy<T, U>` | `std.security.declassify.DeclassificationStrategy` |

```etas
public enum SecurityError {
    Rejected,
    Denied,
    InvalidReason,
    Unavailable,
    StrategyMismatch,
}
```

| `std.security.declassify` API | Return Type | Contract |
|---|---|---|
| `sanitize<T, U>(value: Untrusted<T>, strategy: SanitizationStrategy<T, U>)` | `Sanitized<U> ![Error<SecurityError>]` | Execute the validated typed strategy and retain its processing provenance. |
| `declassify<T, U>(value: Secret<T>, strategy: DeclassificationStrategy<T, U>, reason: string)` | `Sanitized<U> ![Error<SecurityError>]` | Standard handling consumes `Secret::declassify`; retain it in requested/default metadata, authorize release and preserve provenance. |

| Strategy / Value | Contract |
|---|---|
| Strategy handle | Immutable opaque reference issued through a trusted binding; carries implementation, revision and exact input/output types. |
| Strategy body | May be checked Etas `T -> Result<U, SecurityError> ![]`; binding evidence associates it with the protected contract. |
| Selection | Every call requires an explicit strategy. Helpers such as `sanitize.html` must define and select their own. |
| Result | `Sanitized<U>` records the processing contract, not universal safety. Preserve nested trust labels and data-channel placement; instruction-channel promotion needs separate evidence. |
| Secret input | `Secret<T>` is a typed trust wrapper. It is not `std.secret.SecretValue<K>`, an opaque host-secret handle requiring its own authorized operations. |
| Ownership | Import strategies/APIs from `std.security.declassify`; granting release uses the existing runtime authority mechanism. |

### 8.2 Sanitization

| Sanitization Step | Outcome |
|---|---|
| Validate strategy and input/output evidence | Missing: `Unavailable`; incompatible: `StrategyMismatch`. |
| Execute deterministic validation/transformation | Only the strategy's protected frame receives the untrusted payload; rejection raises `Error<SecurityError>`. |
| Validate output | Construct `Sanitized<U>` with processing provenance. |
| Authority | No secret access, implicit model call or host request. Etas may implement transformation; protected bindings own wrapper access/construction. |

### 8.3 Secret Release And Audit

| Release Step | Outcome |
|---|---|
| Trim/check reason | Empty reason: `InvalidReason`. |
| Validate strategy identity/revision/types | Missing implementation: `Unavailable`; mismatched evidence: `StrategyMismatch`. |
| Authorize exact strategy before payload access | Denied: `Denied`; inherited trace specs and approvals still apply. |
| Execute and validate | Rejection: `Rejected`; success: `Sanitized<U>` with release provenance. |

The operation requests a new checked action `Secret::declassify` on the existing
Secret owner. Its inferred signature binders carry `T` and `U`, with zero static
selectors. Its payload carries the secret wrapper, typed strategy and reason.

```etas
impl std.effects.Secret {
    action<T, U> declassify(
        value: std.security.trust.Secret<T>,
        strategy: DeclassificationStrategy<T, U>,
        reason: string,
    ) -> Sanitized<U>;
}
```

The default handler enforces strategy-scoped grants, current trace specs and
approvals, then performs the protected transformation. The residual public row
is `![Error<SecurityError>]`; authorization follows requested
`Secret::declassify`, not a fabricated escaping `Secret` tag. A raw perform with
no covering handler also carries that action in its escaping row.
Custom handler support must preserve the
protected release check before any secret access or result-wrapper creation.

| Audit / Protection Rule | Requirement |
|---|---|
| Record | Strategy identity/revision, input/output type identities, caller trace, authorization outcome, reason and result status. |
| Redaction | The reason is caller-supplied audit data; redact normally. Exclude secret payloads/intermediates from ordinary errors, logs and traces. |
| Failure | Record authorization and strategy failures through the existing trace mechanism. |
| Protected operations | Raw access and release-provenance construction require protected bindings; casts/wrapper constructors cannot discard nested secrecy or forge release. |
| Limits | Inherit budgets/cancellation. Identity release still requires an explicit strategy and ordinary authorization. |

## 9. Collections And Key Contracts

### 9.1 Shared Rules And Cost Model

These std APIs follow the [literal, indexing and value-semantics rules](02-general-programming-constructs.md#7-composite-types). Updates return new values, without implicit `var self`; discarding the result leaves the original unchanged.

| Shared Contract | Required Behavior |
|---|---|
| Empty field defaults | Array/List/Map/Set/Stack/Queue/Deque/OrderedMap/OrderedSet/PriorityQueue use standard zero-argument `new()`; Slice uses an empty view. Preserve Hash/Order bounds, without element defaults. Resolved identities only, not arbitrary `new` methods. |
| Configuration | BoundedDeque/BitSet and custom comparators require explicit initialization; never guess capacity, universe or private metadata. |
| Private storage | Lengths, capacity, backing, tree heights, seeds and heap indexes are not writable fields or forgeable constructor inputs. |
| Snapshots | Updates preserve retained values, views and iterators; sharing/COW is permitted. |
| Checked access | Existing `Index` conversion applies: invalid `get` returns None; `at`, indexed updates and checked slicing raise `Error<IndexError>`. |
| Allocation | Checked size arithmetic and inherited limits; overflow/exhaustion are execution faults, not wrapped lengths or successful truncation. |
| Contents | Preserve element effects, captures, secrecy and scope/affine restrictions; containers cannot hide invalid copies/escapes. |
| Equality | Arrays/lists/slices/stacks/queues/deques compare logical sequences; maps compare bindings and sets membership, regardless of insertion order, storage or seeds. Require element equality and map-value equality. Custom-order containers and priority queues have no implicit Eq/Hash. |
| Stable iteration | Maps/sets retain first-insertion order; replacement keeps position, removal/reinsertion appends. Evaluate literal entries in source order, including overwritten duplicates. |

Costs count elements, excluding iterator, hashing, comparison, callback and element-copy work. Expected hash bounds assume suitable distribution; collisions may cause O(n) lookup, not a worst-case security guarantee. Shared array/hash backing may require O(n) header copying, not deep payload copies; persistent trees copy O(log n) paths. Queue/deque amortization assumes linear updates, not repeated branching from one snapshot. Read-only queries must not copy whole containers.

### 9.2 Equality, Hashing And Order

| `std.collections` Contract / API | Result | Required Behavior |
|---|---|---|
| `Eq` | Type spec | Evidence that the existing value equality is reflexive, symmetric and transitive. It does not introduce an overload of `==`. |
| `Hash ~ Eq` | Behavioral type spec | Requires `hash(self, state: Hasher) -> Hasher ![]`. Feed the value into a value-semantic hash state; equal values must produce the same final hash from the same initial state. |
| `Order` | Behavioral type spec | Requires `compare(self, other: Self) -> i32 ![]`; negative, zero and positive mean less, equivalent and greater. Comparison defines a stable total order and equivalence relation. |
| `Hasher::new(seed: u64 = 0)` | `Hasher ![]` | Create an empty deterministic non-cryptographic state. The default constructor performs no implicit entropy or host action. |
| `hasher.write(data: bytes)` | `Hasher ![]` | Return a state extended by these bytes, preserving the input state. Processing is linear in input bytes. |
| `hasher.finish()` | `u64 ![]` | Observe the current digest without changing the state. Hash values are not a persistent encoding, signature, or cryptographic digest. |

| Equality / Hash / Order Rule | Requirement |
|---|---|
| Standard identity | Recognize the resolved `Eq` spec, not its spelling. Explicit conformance must pass the same evidence checks; it cannot assert arbitrary non-reflexive equality. |
| Primitive evidence | Integers, booleans, chars, strings and bytes receive `Eq`/`Hash`. |
| Structural evidence | Finite tuples/records/enums and supported collections require corresponding component evidence. Ordinary nominal data gets checked structural hashing unless an explicit conforming implementation is supplied; no derive keyword. |
| Hash representation | Hash logical values and nominal identity, not addresses/layout; frame fields and variants unambiguously. |
| Non-data values | Functions, handlers, secrets and resource handles do not acquire equality/hash from a comparable implementation address. |
| Raw floats | `f32`/`f64` have no `Eq`/`Hash`: NaN breaks reflexivity. A nominal wrapper over normalized integer/byte encodings can define a key; wrapping an unchanged float field is insufficient. |
| Float `Order` | Negative encodings in reverse bit order, then nonnegative encodings in bit order. Distinguish signed zeros/NaN encodings; identical encodings compare as zero. This neither implies `Eq` nor changes float `==`. |
| Callback behavior | Hashing/comparators are deterministic, non-suspending, independent of mutable captured/resource state, and have no observable requested actions. `![]` alone is insufficient. |
| Algebraic laws | User lawfulness is an implementation obligation, not proved by conformance. Violations must not cause memory unsafety or authority bypass. |
| Reproducibility | Equal hashes are required within the same algorithm/version and initial state, not across releases. |
| Container hashing | Seeds cannot change iteration or logical equality; map/set hashing is independent of insertion order and private hasher. |

### 9.3 Arrays, Lists And Slices

Unless a row shows an effect, its escaping row is `![]`. `from_iter` consumes
the pure iterator in order without first making a second complete input copy.

| Owner / API | Return Type | Behavior And Cost |
|---|---|---|
| `Array<T>::new()` | `Array<T>` | Empty array; `O(1)`. |
| `Array<T>::from_iter(items: Iter<T>)` | `Array<T>` | Bulk construction; `O(n)` excluding iterator work. |
| `Array<T>::init<effect E>(count: usize, f: usize -> T ![E])` | `Array<T> ![E]` | Call f once per index from 0 to count-1 in order; O(count) plus callback work. Zero calls none. Failure stops later callbacks; no partial array returned. |
| `Array<T>::repeat(count: usize, value: T)` | `Array<T>` | Value copies in every position; O(count). T must permit repetition; this cannot clone an affine handle or introduce a shared mutable object. |
| `array.split_at<I ~ Index>(index: I)` | `(Slice<T>, Slice<T>) ![Error<IndexError>]` | Views before/from index; 0 and len are valid; O(1) construction. |
| `array.retain<effect E>(predicate: T -> bool ![E])` | `Array<T> ![E]` | Return a filtered value, not receiver mutation; input-order callbacks once per item, O(n) plus callback work. |
| `array.len()`, `is_empty()` | `usize`, `bool` respectively | `O(1)`. |
| `array.get<I ~ Index>(index: I)` | `Option<T>` | Optional access; `O(1)`. |
| `array.at<I ~ Index>(index: I)` | `T ![Error<IndexError>]` | Checked access; `O(1)`. |
| `array.first()`, `last()` | `Option<T>` | First/last element; `None` on empty; `O(1)`. |
| `array.push(value: T)` | `Array<T>` | Append; amortized `O(1)` with reusable backing. |
| `array.pop()` | `(Array<T>, Option<T>)` | Remove the last element; `O(1)` with reusable backing. Empty returns an empty array and `None`; do not rebuild the prefix by traversal. |
| `array.extend(values: Array<T>)` | `Array<T>` | Append in argument order; amortized `O(m)` with reusable backing. |
| `array.set<I ~ Index>(index: I, value: T)` | `Array<T> ![Error<IndexError>]` | Replace an existing element; `O(1)` with reusable backing. |
| `array.insert<I ~ Index>(index: I, value: T)` | `Array<T> ![Error<IndexError>]` | Insert before the index; `len()` is allowed; `O(n)`. |
| `array.remove<I ~ Index>(index: I)` | `(Array<T>, T) ![Error<IndexError>]` | Remove an existing index and return its old value; `O(n)`. |
| `array.reverse()` | `Array<T>` | Reversed value; `O(n)`. |
| `array.clear()` | `Array<T>` | Empty value; old snapshots remain valid. |
| `array.iter()` | `Iter<T>` | Lazy element-order snapshot; `O(1)` construction. |
| `List<T>::new()`, `List<T>::from_iter(items: Iter<T>)` | `List<T>` | Empty / ordered bulk construction; `O(1)` / `O(n)`. |
| `list.len()`, `is_empty()` | `usize`, `bool` respectively | `len` is `O(n)`; emptiness is `O(1)`. |
| `list.head()`, `tail()` | `Option<T>`, `Option<List<T>>` respectively | `None` on empty; otherwise observe head/tail; `O(1)`. |
| `list.get<I ~ Index>(index: I)` | `Option<T>` | Traverse to the requested position; `O(n)` worst case. |
| `list.at<I ~ Index>(index: I)` | `T ![Error<IndexError>]` | Checked positional access; `O(n)` worst case. |
| `list.push(value: T)` | `List<T>` | Prepend, equivalent to `value :: self`; `O(1)`. |
| `list.pop()` | `(List<T>, Option<T>)` | Return tail and head; empty returns itself and `None`; `O(1)`. |
| `list.extend(prepended: List<T>)` | `List<T>` | Preserve the existing cons-oriented contract: `prepended` followed by `self`; `O(m)`, sharing the old tail. Unlike array `extend`, this prepends. |
| `list.reverse()` | `List<T>` | Reversed list; `O(n)`. |
| `list.clear()` | `List<T>` | Empty value; old snapshots remain valid. Releasing unshared nodes may take `O(n)`. |
| `list.iter()` | `Iter<T>` | Lazy head-to-tail snapshot; `O(1)` construction. |
| `slice.len()`, `is_empty()` | `usize`, `bool` respectively | `O(1)`. |
| `slice.get<I ~ Index>(index: I)` | `Option<T>` | Index relative to the view; `O(1)`. |
| `slice.at<I ~ Index>(index: I)` | `T ![Error<IndexError>]` | Checked view-relative access; `O(1)`. |
| `slice.first()`, `last()` | `Option<T>` | First/last view element; `O(1)`. |
| `slice.to_array()` | `Array<T>` | Materialize this view, not its full source; `O(n)`. |
| `slice.iter()` | `Iter<T>` | Lazy view-order snapshot; `O(1)` construction. |

Array/slice views take O(1) to construct, retain their source and follow existing range boundaries. Rebinding the source cannot change a view; constructors cannot forge out-of-bounds views. Releasing unshared storage, including clear, may take linear time.

### 9.4 Maps And Sets

Map keys/set elements require `Hash ~ Eq`, including literals/generics; stored map values need no Hash. `new()` uses `Hasher::new()`; `with_hasher` starts each key hash from its independent stored base. Section 9.1 qualifies expected costs.

| Owner / API | Return Type | Behavior And Cost |
|---|---|---|
| `Map<K, V>::new()`, `Map<K, V>::with_hasher(base: Hasher)` | `Map<K, V>` | Empty map; `O(1)`. |
| `Map<K, V>::from_entries(items: Iter<(K, V)>)` | `Map<K, V>` | Bulk build in iterator order; duplicate keys keep the last value and first position; expected `O(n)`. |
| `map.len()`, `is_empty()` | `usize`, `bool` respectively | `O(1)`. |
| `map.get(key: K)` | `Option<V>` | Missing is `None`; expected `O(1)`. |
| `map.contains_key(key: K)` | `bool` | Membership; expected `O(1)`. |
| `map.insert(key: K, value: V)` | `Map<K, V>` | Insert/replace, retaining an existing key's position; expected amortized `O(1)` with reusable backing. |
| `map.remove(key: K)` | `Map<K, V>` | Remove if present; missing is unchanged; expected amortized `O(1)` with reusable backing. |
| `map.take(key: K)` | `(Map<K, V>, Option<V>)` | Remove and return the old value; same bounds as `remove`. |
| `map.update<effect E>(key: K, f: Option<V> -> Option<V> ![E])` | `Map<K, V> ![E]` | Call `f` once; `Some` inserts/replaces and `None` removes; no mutable entry reference escapes. |
| `map.merge<effect E>(other: Map<K, V>, resolve: (K, V, V) -> V ![E])` | `Map<K, V> ![E]` | Visit `other` in iteration order; resolve only conflicts using key/left/right values. Retain left positions and append new right keys; expected `O(n + m)` plus callbacks. |
| `map.iter()`, `keys()`, `values()` | `Iter<(K, V)>`, `Iter<K>`, `Iter<V>` respectively | Lazy insertion-order snapshots; traversal linear in live entries with amortized bounded tombstone work. |
| `map.clear()` | `Map<K, V>` | Empty map retaining its hashing policy. |
| `Set<T>::new()`, `Set<T>::with_hasher(base: Hasher)` | `Set<T>` | Empty set; `O(1)`. |
| `Set<T>::from_iter(items: Iter<T>)` | `Set<T>` | Keep first occurrences in input order; expected `O(n)`. |
| `Set<T>::from_list(items: List<T>)` | `Set<T>` | Compatibility convenience with the same semantics as `Set::from_iter(items.iter())`. |
| `set.len()`, `is_empty()` | `usize`, `bool` respectively | `O(1)`. |
| `set.contains(value: T)` | `bool` | Membership; expected `O(1)`. |
| `set.insert(value: T)`, `remove(value: T)` | `Set<T>` | Existing insert/missing remove leaves the logical value unchanged; expected amortized `O(1)` with reusable backing. |
| `set.union(other: Set<T>)` | `Set<T>` | Left order, then previously absent right elements; expected `O(n + m)`. |
| `set.intersection(other: Set<T>)`, `difference(other: Set<T>)` | `Set<T>` | Retain qualifying left elements in left order; expected `O(n + m)`. |
| `set.symmetric_difference(other: Set<T>)` | `Set<T>` | Left-only elements, then right-only elements; expected `O(n + m)`. |
| `set.is_subset(other: Set<T>)`, `is_disjoint(other: Set<T>)` | `bool` | Membership tests with short circuiting; expected `O(n + m)`. |
| `set.iter()` | `Iter<T>` | Lazy insertion-order snapshot. |
| `set.clear()` | `Set<T>` | Empty set retaining its hashing policy. |

`Map::from_entries(List<(K, V)>)` delegates to the iterator overload. Rehash/removal/compaction preserve survivor order; equal-key replacement retains the stored representative. Failed callbacks return no updated container and do not undo completed external actions.

### 9.5 Stacks, Queues And Deques

| Owner / API | Return Type | Behavior And Cost |
|---|---|---|
| `Stack<T>::new()`, `Queue<T>::new()`, `Deque<T>::new()` | Respective container | Empty value; `O(1)`. |
| `C::from_iter(items: Iter<T>)` for each container C | Respective container | `O(n)` bulk build; iterator order is the subsequent pop order for stack/queue and front-to-back order for deque. |
| Each container's `len()`, `is_empty()` | `usize`, `bool` respectively | `O(1)`. |
| `stack.push(value: T)`, `queue.push(value: T)` | Respective container | Add to stack top / queue back; amortized `O(1)` with reusable backing. |
| `stack.pop()`, `queue.pop()` | `(Container<T>, Option<T>)` | Remove stack top / queue front; `None` on empty; amortized `O(1)`. `Container` here denotes the respective owner, not a new type. |
| `stack.peek()`, `queue.peek()` | `Option<T>` | Observe the next pop result without removing it; `O(1)`. |
| `deque.push_front(value: T)`, `push_back(value: T)` | `Deque<T>` | Add at the selected end; amortized `O(1)`. |
| `deque.pop_front()`, `pop_back()` | `(Deque<T>, Option<T>)` | Remove at the selected end; `None` on empty; amortized `O(1)`. |
| `deque.peek_front()`, `peek_back()` | `Option<T>` | Observe an end without removal; `O(1)`. |
| Each container's `iter()` | `Iter<T>` | Stack pop order / FIFO order / front-to-back order; linear traversal. |
| Each container's `clear()` | Respective container | Empty value; retained snapshots remain unchanged. |

Queue/deque rebalancing may take O(n), subject to amortized bounds; peeks must not repeatedly rebuild storage. These value containers are not synchronized shared queues.

### 9.6 Ordered Maps And Sets

Default construction requires `K ~ Order` / `T ~ Order`. The existing
`new(compare: (K, K) -> i32 ![])` or element-equivalent overload selects a
custom total order. Comparator equivalence, not an unrelated `==`, identifies
keys. Replacing an equivalent key retains its original representative.

| Owner / API | Return Type | Behavior And Cost |
|---|---|---|
| `OrderedMap<K, V>::new()`, `OrderedMap<K, V>::new(compare: (K, K) -> i32 ![])` | `OrderedMap<K, V>` | Empty map; `O(1)`. |
| `OrderedMap<K, V>::from_entries(items: Iter<(K, V)>)`, `OrderedMap<K, V>::from_entries(items: Iter<(K, V)>, compare: (K, K) -> i32 ![])` | `OrderedMap<K, V>` | Default/custom-order bulk build; last equivalent value wins while the first key representative is retained; `O(n log n)` comparisons or better. |
| `ordered_map.len()`, `is_empty()` | `usize`, `bool` respectively | `O(1)`. |
| `ordered_map.get(key: K)`, `contains_key(key: K)` | `Option<V>`, `bool` respectively | Ordered lookup; `O(log n)` comparisons. |
| `ordered_map.insert(key: K, value: V)`, `remove(key: K)` | `OrderedMap<K, V>` | Balanced update; `O(log n)` comparisons/path work. Missing removal preserves the value. |
| `ordered_map.take(key: K)` | `(OrderedMap<K, V>, Option<V>)` | Remove and return the old value; `O(log n)`. |
| `ordered_map.first()`, `last()` | `Option<(K, V)>` | Least/greatest entry; `O(log n)` or better. |
| `ordered_map.lower_bound(key: K)`, `upper_bound(key: K)` | `Option<(K, V)>` | First key greater than or equal to / strictly greater than the argument; `O(log n)`. |
| `ordered_map.iter()`, `keys()`, `values()` | `Iter<(K, V)>`, `Iter<K>`, `Iter<V>` respectively | Ascending key order; `O(n)` traversal and `O(log n)` cursor state. |
| `ordered_map.range(lower: Option<K>, upper: Option<K>, include_lower: bool = true, include_upper: bool = false)` | `Iter<(K, V)>` | Lazy bounded traversal; `None` is unbounded; `O(log n + k)` consumption. |
| `OrderedSet<T>::new()`, `OrderedSet<T>::new(compare: (T, T) -> i32 ![])` | `OrderedSet<T>` | Empty set; `O(1)`. |
| `OrderedSet<T>::from_iter(items: Iter<T>)`, `OrderedSet<T>::from_iter(items: Iter<T>, compare: (T, T) -> i32 ![])` | `OrderedSet<T>` | Default/custom-order bulk build; retain the first equivalent representative; `O(n log n)` comparisons or better. |
| `ordered_set.len()`, `is_empty()` | `usize`, `bool` respectively | `O(1)`. |
| `ordered_set.contains(value: T)` | `bool` | `O(log n)`. |
| `ordered_set.insert(value: T)`, `remove(value: T)` | `OrderedSet<T>` | Balanced update; `O(log n)`. |
| `ordered_set.first()`, `last()`, `lower_bound(value: T)`, `upper_bound(value: T)` | `Option<T>` | Corresponding ordered-map rule; `O(log n)` or better. |
| `ordered_set.iter()` | `Iter<T>` | Ascending order; `O(n)` traversal. |
| `ordered_set.range(lower: Option<T>, upper: Option<T>, include_lower: bool = true, include_upper: bool = false)` | `Iter<T>` | The same bound rules and `O(log n + k)` consumption. |
| `ordered_set.union(other: OrderedSet<T>)`, `intersection(other: OrderedSet<T>)`, `difference(other: OrderedSet<T>)`, `symmetric_difference(other: OrderedSet<T>)` | `OrderedSet<T> ![Error<CollectionError>]` | Ascending merge, O(n + m) comparisons/output work; equivalent representatives prefer the left input. |
| `ordered_set.is_subset(other: OrderedSet<T>)`, `is_disjoint(other: OrderedSet<T>)` | `bool ![Error<CollectionError>]` | Short-circuit ordered merge; O(n + m) comparisons or better. |
| `ordered_map.split_at_key(key: K)` | `(OrderedMap<K, V>, OrderedMap<K, V>)` | Keys below / at-or-above key; same comparator; O(log n) tree-path work with sharing. |
| `ordered_set.split_at_value(value: T)` | `(OrderedSet<T>, OrderedSet<T>)` | Same split rule for values. |
| Either container's `clear()` | Respective container | Empty value retaining the comparator. |

Rows without an explicit effect have `![]`. Binary ordered-set operations
require the same comparator identity/profile; copied containers preserve it.
Different custom comparator instances raise `IncompatibleComparator`, even if
users believe them equivalent; do not attempt extensional flow equality.
Inverted or mutually exclusive bounds
produce an empty iterator. These key bounds deliberately do not use `Range<K>`:
the language's `Range<I>` requires `Index`, whereas ordered keys may be strings
or other ordered data. Shape balancing and deletion must retain height/index
invariants in both current and previously shared versions.

### 9.7 Priority Queues

Default construction requires `P ~ Order`; a comparator overload accepts
`(P, P) -> i32 ![]`. Greater priority is popped first. Equal priorities are
FIFO by insertion time, independently of physical slot reuse or compaction.

| `PriorityQueue<T, P>` API | Return Type | Behavior And Cost |
|---|---|---|
| `PriorityQueue::new()`, `PriorityQueue::new(compare: (P, P) -> i32 ![])` | `PriorityQueue<T, P>` | Empty queue; `O(1)`. |
| `PriorityQueue::from_entries(items: Iter<(P, T)>)`, `PriorityQueue::from_entries(items: Iter<(P, T)>, compare: (P, P) -> i32 ![])` | `PriorityQueue<T, P>` | Default/custom-order bulk heap construction; `O(n)` comparisons. Input order breaks ties. |
| `len()`, `is_empty()` | `usize`, `bool` respectively | `O(1)`. |
| `push(value: T, priority: P)` | `PriorityQueue<T, P>` | `O(log n)` comparisons; amortized logarithmic update work with reusable backing. |
| `peek()`, `peek_entry()` | `Option<T>`, `Option<(P, T)>` respectively | Observe the next pop value/entry; `O(1)` after heap initialization. |
| `pop()` | `(PriorityQueue<T, P>, Option<T>)` | Remove the highest-priority value; empty yields `None`; amortized `O(log n)` comparisons/work. |
| `pop_entry()` | `(PriorityQueue<T, P>, Option<(P, T)>)` | Same operation retaining the removed priority. |
| `iter()` | `Iter<(P, T)>` | Live entries in insertion order, not priority order; amortized linear traversal in live storage. |
| `push_pop(value: T, priority: P)` | `(PriorityQueue<T, P>, T)` | Equivalent to push then pop, including FIFO ties; O(log(n + 1)) comparisons, and empty input returns the new value with an empty queue. |
| `replace_top(value: T, priority: P)` | `(PriorityQueue<T, P>, Option<T>)` | Pop old top then push new value; on empty insert and return None; O(log(n + 1)). |
| `to_sorted_array()` | `Array<T>` | Descending priority, FIFO ties; O(n log(n + 1)) comparisons; original queue unchanged. |
| `clear()` | `PriorityQueue<T, P>` | Empty queue retaining its comparator. |

All rows have `![]`. Logical backing storage must remain `O(n + 1)` in live
entries, not cumulative pushes. Popping replaces/removes payloads and eventually
reclaims empty slots; an empty queue retains no historical slot sequence.
Compaction may occasionally take linear work but must be amortized across
updates, preserve tie order and snapshots, and use checked ticket/index arithmetic.
Retained old snapshots account for their own reachable storage, not a leak in
the current queue. Native heap comparison counts alone do not establish these
storage, copying or allocation contracts for the source SDK.

### 9.8 Bytes

`bytes` is immutable. Receiver `len`, `get`, `at`, checked slicing and `iter`
share the following rules. Omitted rows mean `![]`. No implicit text decoding
or normalization (see section 1.10).

| `std.bytes` API | Return Type | Behavior And Cost |
|---|---|---|
| `empty()` | `bytes` | Empty in `O(1)`. |
| `from_array(values: Array<u8>)`, `to_array(value: bytes)` | `bytes`, `Array<u8>` | Preserve byte order in `O(n)` or reuse backing. |
| `len(value: bytes)`, `is_empty(value: bytes)` | `usize`, `bool` respectively | `O(1)`. |
| `get<I ~ Index>(value: bytes, index: I)` | `Option<u8>` | `O(1)`, invalid gives `None`. |
| `at<I ~ Index>(value: bytes, index: I)` | `u8 ![Error<IndexError>]` | Checked in `O(1)`. |
| `slice<I ~ Index>(value: bytes, range: Range<I>)` | `bytes ![Error<IndexError>]` | Checked range, may share backing. |
| `iter(value: bytes)` | `Iter<u8>` | Lazy ordered snapshot, `O(1)` creation, linear traversal. |
| `concat(parts: Array<bytes>)`, `join(parts: Array<bytes>, separator: bytes)` | `bytes` | Checked ordered assembly in `O(part count + output bytes)`. Join separates adjacent parts only. Empty input gives empty output. |
| `starts_with(value: bytes, prefix: bytes)`, `ends_with(value: bytes, suffix: bytes)` | `bool` | Exact match including empty prefix/suffix. |
| `find(value: bytes, pattern: bytes)`, `rfind(value: bytes, pattern: bytes)` | `Option<usize>` | First / last start, `None` on miss. Empty matches at 0 / length. |
| `contains(value: bytes, pattern: bytes)` | `bool` | Equivalent to `find(...).is_some()`. |

For each `N` in `i16, i32, i64, i128, u16, u32, u64, u128`, `std.bytes`
exports concrete `read_N_le(value: bytes) -> Option<N>` and
`write_N_le(value: N) -> bytes` flows such as `read_u32_le` and `write_u32_le`.
Suffix `_le` selects little endian and `_be` counterparts select big endian.
Use the exact type width and two's complement for signed values. Short or
long input gives `None`. Host byte order never affects results.

### 9.9 Bit Sets

`std.collections.BitSet` represents a fixed universe [0, size), with immutable
value semantics. Let w be its number of storage words and k its set-bit count.

| API | Result | Contract / Cost |
|---|---|---|
| `BitSet::new(size: usize)` | `BitSet ![]` | All bits clear; zero-size universe is valid; O(w). |
| `BitSet::from_indices(size: usize, indices: Iter<usize>)` | `BitSet ![Error<IndexError>]` | Insert checked indices; duplicates harmless; O(w + input count). |
| `universe_len()`, `count()`, `is_empty()` | `usize`, `usize`, `bool`, all `![]` | Universe size / set-bit count / no set bits; O(1) / O(w) or cached / O(w) or cached. |
| `contains<I ~ Index>(index: I)` | `bool ![]` | False for invalid/out-of-universe indices; O(1). |
| `insert<I ~ Index>(index: I)`, `remove<I ~ Index>(index: I)` | `BitSet ![Error<IndexError>]` | Checked value update; O(1) with reusable storage, up to O(w) with shared backing. |
| `union(other: BitSet)`, `intersection(other: BitSet)`, `difference(other: BitSet)`, `symmetric_difference(other: BitSet)` | `BitSet ![Error<CollectionError>]` | Word-wise operation; equal universe lengths required, otherwise IncompatibleBounds; O(w). |
| `is_subset(other: BitSet)`, `is_disjoint(other: BitSet)` | `bool ![Error<CollectionError>]` | Same universe check; short-circuit word scan, O(w). |
| `complement()`, `clear()` | `BitSet ![]` | Flip within the universe / clear all bits; preserve size, mask unused tail bits; O(w). |
| `iter()` | `Iter<usize> ![]` | Ascending set indices; O(w + k) traversal, no array materialization. |

Eq/Hash include both universe length and membership, never padding or storage
capacity. This type is not implicitly interchangeable with Set<usize>.

### 9.10 Bounded Deques

`std.collections.BoundedDeque<T>` stores a bounded sequence of values. Tasks can exchange messages through the [scoped channel API](16-concurrency.md#118-scoped-message-channels).
`OverflowPolicy` is the enum `Reject, DropFront, DropBack`.

| API | Result | Contract |
|---|---|---|
| `BoundedDeque<T>::new(capacity: usize, overflow: OverflowPolicy = Reject)` | `BoundedDeque<T> ![Error<CollectionError>]` | Positive capacity; zero is InvalidCapacity. |
| `push_front(value: T)`, `push_back(value: T)` | `(BoundedDeque<T>, Option<T>) ![Error<CollectionError>]` | If full, Reject raises Full; otherwise evict the selected old end before inserting, and return the evicted value. No eviction returns None. |
| `pop_front()`, `pop_back()` | `(BoundedDeque<T>, Option<T>) ![]` | Empty returns unchanged value and None; normal deque order. |
| `peek_front()`, `peek_back()` | `Option<T> ![]` | Observe without removal. |
| `len()`, `capacity()`, `is_empty()`, `is_full()` | `usize`, `usize`, `bool`, `bool`, all `![]` | O(1) observations. |
| `iter()`, `clear()` | `Iter<T> ![]`, `BoundedDeque<T> ![]` | Snapshot traversal / empty value retaining capacity and overflow policy. |

Deque amortized/COW costs apply. Eq/Hash require corresponding T evidence and
include capacity, overflow policy and logical sequence. Overflow never blocks
a task or silently changes policy; backpressure belongs to stream/synchronization.

## 10. Iteration And Effectful Consumption

### 10.1 Pure Lazy Iterator Contract

`items::Iterable<T>::iter()` returns a pure lazy `Iter<T>` snapshot. `iter.next() -> Option<(T, Iter<T>)> ![]` returns an item/remainder or None at exhaustion. Reuse repeats the observation, not a shared mutable cursor; captured bindings cannot violate this rule. Adapters defer callbacks/output until consumption; effectful callbacks use section 10.2. Finite inputs remain finite and inherited limits apply.

| `Iter<T>` API | Return Type | Contract |
|---|---|---|
| `Iter::empty()` | `Iter<T> ![]` | Empty iterator. |
| `Iter::once(value: T)`, `Iter::repeat_n(value: T, count: usize)` | `Iter<T> ![]` | One item / a finite repeated value; preserve value-copy and affine restrictions; O(1) cursor state. |
| `Iter::init(count: usize, f: usize -> T ![])` | `Iter<T> ![]` | Lazy indexed generation; no callback at construction, increasing indices when consumed. |
| `Iter::unfold<S>(state: S, step: S -> Option<(T, S)> ![])` | `Iter<T> ![]` | Explicit state transition; None ends the sequence. Reusing an iterator repeats the same observation; no shared mutable cursor. |
| `peek()` | `Option<T> ![]` | Observe the next element without returning a different cursor. May recompute pure work; not an implicit memoization promise. |
| `scan<A, U>(initial: A, step: (A, T) -> (A, U) ![])` | `Iter<U> ![]` | Thread explicit accumulator state, emitting one U per input; does not emit initial itself. |
| `iter.flatten()` | `Iter<U> ![]` | For `Iter<Iter<U>>`, concatenate in outer/inner order as `flat_map(identity)`. |
| `next()` | `Option<(T, Iter<T>)> ![]` | One step with no update to another observer's iterator. |
| `map<U>(f: T -> U ![])` | `Iter<U> ![]` | Apply a pure callback once per requested element. |
| `filter(predicate: T -> bool ![])` | `Iter<T> ![]` | Yield matching elements in input order. |
| `filter_map<U>(f: T -> Option<U> ![])` | `Iter<U> ![]` | Yield each `Some` payload and skip `None`. |
| `flat_map<U>(f: T -> Iter<U> ![])` | `Iter<U> ![]` | Concatenate the produced iterators in outer/inner order. |
| `chain(other: Iter<T>)` | `Iter<T> ![]` | All left elements, then all right elements. |
| `zip<U>(other: Iter<U>)` | `Iter<(T, U)> ![]` | Stop when either input is exhausted. |
| `enumerate()` | `Iter<(usize, T)> ![]` | Zero-based ordinal/item pairs. |
| `take(count: usize)`, `skip(count: usize)` | `Iter<T> ![]` | First at most `count` elements / remainder after at most that many. Zero is valid. |
| `take_while(predicate: T -> bool ![])`, `skip_while(predicate: T -> bool ![])` | `Iter<T> ![]` | Prefix selected/rejected by the predicate; preserve order. |
| `chunks(size: usize)` | `Iter<Array<T>> ![Error<CollectionError>]` | Non-overlapping chunks, with a possibly shorter final chunk. Reject zero at adapter construction. |
| `windows(size: usize)` | `Iter<Array<T>> ![Error<CollectionError>]` | Overlapping full windows, advancing one item each time; no output when the input is shorter than `size`. Reject zero at construction. |
| `step_by(step: usize)` | `Iter<T> ![Error<CollectionError>]` | Yield input ordinals `0, step, 2 * step, ...`; reject zero at construction. |

`CollectionError` is an ordinary standard ADT:

```etas
public enum CollectionError {
    InvalidChunkSize(usize),
    InvalidWindowSize(usize),
    InvalidStep(usize),
    InvalidCapacity(usize),
    Full,
    IncompatibleBounds,
    IncompatibleComparator,
}
```

| Lazy Adapter Rule | Requirement |
|---|---|
| Callbacks | Deterministic; no mutable captured-state observation or observable actions, including default-handled actions. Stateful/effectful callbacks use section 10.2 consumers. |
| Storage | Constant cursor state plus retained input; `flat_map` also keeps its active inner iterator. `chunks`/`windows` may buffer up to `size` items, not all consumed prefixes. |
| Output snapshots | Previously emitted arrays remain unchanged. Copying a window can cost `O(size)`; overlapping output does not promise linear total copying. |
| Failures | Validate zero sizes/steps at construction. Callback/iteration execution still obeys inherited limits. |

### 10.2 Consumers And Callback Effects

Consumers call back sequentially, at most once per visited element per traversal. Existing `effect E` polymorphism preserves actions, captures, determinism, handlers/specs, limits and cancellation. Failure stops consumption without undoing external actions; no implicit retry, resampling or parallelism.

| `Iter<T>` API | Return Type | Contract |
|---|---|---|
| `collect()`, `to_array()` | `Array<T> ![]` | Ordered bulk collection; `collect` is the array convenience form, not an unconstrained generic conversion. |
| `to_list()` | `List<T> ![]` | Ordered bulk collection. |
| `iter.unzip()` | `(Array<A>, Array<B>) ![]` | Traverse `Iter<(A, B)>` once, preserving both orders; O(n) work/storage. |
| `min_by_key<K ~ Order>(key: T -> K ![])`, `max_by_key<K ~ Order>(key: T -> K ![])` | `Option<T> ![]` | Compute each visited key once; first equivalent extremum, None on empty. |
| `count()` | `usize ![]` | Number of elements. |
| `nth<I ~ Index>(index: I)` | `Option<T> ![]` | Zero-based access by traversal; invalid/out-of-range is `None`; no shared cursor is advanced. |
| `last()` | `Option<T> ![]` | Traverse to the final item; empty is `None`. |
| `for_each<effect E>(f: T -> unit ![E])` | `unit ![E]` | Visit every element without allocating an output sequence. |
| `map_collect<U, effect E>(f: T -> U ![E])` | `Array<U> ![E]` | Effectful ordered map with eager output. |
| `filter_collect<effect E>(predicate: T -> bool ![E])` | `Array<T> ![E]` | Effectful ordered selection with eager output. |
| `fold<A, effect E>(initial: A, f: (A, T) -> A ![E])` | `A ![E]` | Left fold; empty returns `initial`. |
| `reduce<effect E>(f: (T, T) -> T ![E])` | `Option<T> ![E]` | First element initializes the accumulator; empty is `None`. |
| `any<effect E>(predicate: T -> bool ![E])`, `all<effect E>(predicate: T -> bool ![E])` | `bool ![E]` | Short circuit; empty is `false` / `true` respectively. |
| `find<effect E>(predicate: T -> bool ![E])` | `Option<T> ![E]` | First matching element; stop before later callbacks. |
| `position<effect E>(predicate: T -> bool ![E])` | `Option<usize> ![E]` | First matching ordinal. |
| `min()`, `max()` | `Option<T> ![]` | Require `T ~ Order`; first equivalent minimum/maximum; empty is `None`. |
| `min_by(compare: (T, T) -> i32 ![])`, `max_by(compare: (T, T) -> i32 ![])` | `Option<T> ![]` | The same rule using a supplied total order. |
| `sum()`, `product()` | `T ![]` | Require `T ~ std.math.Number`; left-to-right checked arithmetic; empty identities are zero/one. |

Full traversal costs O(n) plus iterator/callback work; allocation is linear in output. Short circuiting visits no later items. Callback `Result` values are ordinary data, not automatic error propagation. Floating min/max use `Order`, not `std.math`'s NaN rules. Effectful eager mapping:

```etas
flow Visit(values: Array<i32>) -> Array<i32> {
    return values.iter().map_collect((value: i32) => {
        std.io.println("visited");
        return value + 1;
    });
}
```

This retains `Error<IOError>` and requested `Console::stdout_write`, despite default console handling.

### 10.3 Random Access

`std.collections` reuses Iterable/Iter for sequential algorithms; RandomAccess adds indexed access, not a new Sequence container:

```etas
public spec RandomAccess<T> ~ Iterable<T> {
    flow len(self) -> usize ![];
    flow get<I ~ Index>(self, index: I) -> Option<T> ![];
}
```

| Contract | Requirement |
|---|---|
| Snapshot | Finite; iter yields exactly len elements, and get(i) agrees with its zero-based ordinal. Invalid indices return None under Index rules. |
| Cost / purity | len/get are O(1), excluding conversion/element-copy costs; section 10.1 purity applies. No whole-input materialization. These laws/costs are implementation obligations, not proved by signature conformance. |
| Standard instances | Array<T>, Slice<T>, bytes (T = u8). Existing generic get methods supply the requirement; slice indices are view-relative. List, string and Source have no standard conformance. |
| Scope | Ordinary spec evidence; no coercion, mutation, contiguous-storage or zero-copy slicing guarantee. |

## 11. Generic Sequence Algorithms

### 11.1 Sorting, Search And Basic Transforms

These `std.collections` flows preserve inputs. Sequential algorithms use Iter; indexed queries use RandomAccess without copying. Array-producing transforms retain their explicit materialization boundary. Comparator/purity rules follow sections 9.2 and 10; `![]` alone is insufficient.

| API | Return Type | Contract And Cost |
|---|---|---|
| `sort<T ~ Order>(values: Array<T>)`, `stable_sort<T ~ Order>(values: Array<T>)` | `Array<T> ![]` | Ascending; O(n log n) worst-case comparisons. Only stable_sort guarantees equivalent-item input order. |
| `sort_by<T>(values: Array<T>, compare: (T, T) -> i32 ![])`, `stable_sort_by<T>(values: Array<T>, compare: (T, T) -> i32 ![])` | `Array<T> ![]` | Same bounds/stability with supplied total order. |
| `sort_by_key<T, K ~ Order>(values: Array<T>, key: T -> K ![])`, `stable_sort_by_key<T, K ~ Order>(values: Array<T>, key: T -> K ![])` | `Array<T> ![]` | Cache one pure key per item in input order; O(n log n) comparisons. Stable form preserves equivalent-key order. |
| `binary_search<T ~ Order, S ~ RandomAccess<T>>(values: S, key: T)` | `Result<usize, usize> ![]` | Sorted input; Ok(any equivalent index) or Err(insertion position); O(log n) probes/comparisons. |
| `binary_search_by<T, S ~ RandomAccess<T>>(values: S, compare_to_key: T -> i32 ![])` | `Result<usize, usize> ![]` | Same result/cost; monotone less/equal/greater classification. |
| `lower_bound<T ~ Order, S ~ RandomAccess<T>>(values: S, key: T)`, `upper_bound<T ~ Order, S ~ RandomAccess<T>>(values: S, key: T)` | `usize ![]` | First index >= / > key, or len; O(log n) probes/comparisons. |
| `lower_bound_by<T, S ~ RandomAccess<T>>(values: S, compare_to_key: T -> i32 ![])`, `upper_bound_by<T, S ~ RandomAccess<T>>(values: S, compare_to_key: T -> i32 ![])` | `usize ![]` | Same bounds under monotone classification. |
| `merge<T ~ Order>(left: Iter<T>, right: Iter<T>)`, `merge_by<T>(left: Iter<T>, right: Iter<T>, compare: (T, T) -> i32 ![])` | `Iter<T> ![]` | Lazy sorted merge; left wins ties. O(n + m) traversal, O(1) lookahead beyond retained sources; no reads at construction. |
| `dedup<T ~ Eq>(values: Array<T>)` | `Array<T> ![]` | Remove adjacent equal runs, retaining their first element; `O(n)` equality tests. |
| `unique<T ~ Hash>(values: Array<T>)` | `Array<T> ![]` | Remove all later duplicates, retaining first-occurrence order; expected `O(n)`. |
| `partition<T, effect E>(values: Array<T>, predicate: T -> bool ![E])` | `(Array<T>, Array<T>) ![E]` | Matching/nonmatching arrays, each retaining input order; invoke the predicate once per item; `O(n)` plus callback work. |

| Algorithm Boundary | Rule |
|---|---|
| Comparisons | Call order/count is algorithm-dependent; sortedness uses comparator equivalence, not separate ==. No implicit sorting. Invalid order/laws give no search guarantee, never unsafe access or authority bypass. |
| Materialization | Sort may allocate O(n) workspace. Array overloads of merge/merge_by retain Array results via iter/collect, sharing the lazy core. |
| Effects | partition follows section 10.2. Binary-search Err is insertion data, not Error<usize>; no postfix ? required. |

### 11.2 Grouping, Counting And Selection

| API | Result | Contract / Cost |
|---|---|---|
| `group_by<T, K ~ Hash, effect E>(items: Iter<T>, key: T -> K ![E])` | `Map<K, Array<T>> ![E]` | Global grouping; keys in first-seen order and items in input order. Key called once per item; expected O(n), O(n) output. |
| `count_by<T, K ~ Hash, effect E>(items: Iter<T>, key: T -> K ![E])` | `Map<K, usize> ![E]` | First-seen key order; checked counts; expected O(n), O(distinct keys) storage. |
| `frequencies<T ~ Hash>(items: Iter<T>)` | `Map<T, usize> ![]` | count_by with identity. |
| `merge_counts<K ~ Hash>(left: Map<K, usize>, right: Map<K, usize>)` | `Map<K, usize> ![]` | Checked addition on conflicts; left order then new right keys; expected O(n + m). Zero is retained as explicit data. |
| `group_adjacent_by<T, K ~ Eq>(items: Iter<T>, key: T -> K ![])` | `Iter<(K, Array<T>)> ![]` | Only consecutive equal keys; no sorting. Cache boundary lookahead/key. O(n) traversal; buffer the current run, which may be large. |
| `top_k<T ~ Order>(items: Iter<T>, k: usize)`, `bottom_k<T ~ Order>(items: Iter<T>, k: usize)` | `Array<T> ![]` | Highest/lowest k in descending/ascending order; equal items retain input order. Zero consumes none; k > n returns all sorted. |
| `top_k_by<T>(items: Iter<T>, k: usize, compare: (T, T) -> i32 ![])`, `bottom_k_by<T>(items: Iter<T>, k: usize, compare: (T, T) -> i32 ![])` | `Array<T> ![]` | Same tie/output rules with a lawful total comparator. |
| `top_k_by_key<T, K ~ Order>(items: Iter<T>, k: usize, key: T -> K ![])`, `bottom_k_by_key<T, K ~ Order>(items: Iter<T>, k: usize, key: T -> K ![])` | `Array<T> ![]` | Cache exactly one key per visited item; no callback when k = 0. |
| `select_nth<T ~ Order, I ~ Index>(values: Array<T>, index: I)` | `(Array<T>, T) ![Error<IndexError>]` | Return a reordered value and its nth item; preceding/following items compare <=/>= it. Original unchanged; equivalent items need not be stable. O(n) comparisons. |
| `select_nth_by<T, I ~ Index>(values: Array<T>, index: I, compare: (T, T) -> i32 ![])` | `(Array<T>, T) ![Error<IndexError>]` | Same partition contract; invalid index, including any index on empty, raises IndexError. |
| `is_sorted<T ~ Order>(items: Iter<T>)`, `is_sorted_by<T>(items: Iter<T>, compare: (T, T) -> i32 ![])` | `bool ![]` | Nondecreasing; empty/singleton true; stop at first inversion; O(n) comparisons. |
| `partition_point<T, S ~ RandomAccess<T>>(values: S, predicate: T -> bool ![])` | `usize ![]` | True-prefix/false-suffix input; first false or len; O(log n) probes/calls. Invalid monotonicity gives no boundary guarantee, never unsafe access. |
| `dedup_by<T>(values: Array<T>, equal: (T, T) -> bool ![])` | `Array<T> ![]` | Collapse adjacent equivalence runs, retaining first representatives; lawful equivalence required; O(n) comparisons. |
| `dedup_by_key<T, K ~ Eq>(values: Array<T>, key: T -> K ![])`, `unique_by_key<T, K ~ Hash>(values: Array<T>, key: T -> K ![])` | `Array<T> ![]` | Adjacent/global duplicate removal; first representatives retained, key computed once per item. O(n) / expected O(n). |
| `rotate_left<T>(values: Array<T>, count: usize)`, `rotate_right<T>(values: Array<T>, count: usize)` | `Array<T> ![]` | Empty unchanged; count modulo len otherwise; O(n) work, original unchanged. |

| Algorithm Boundary | Rule |
|---|---|
| Top-K cost | For k > 0, retain at most min(k, n) candidates; O(n log(k + 1) + k log(k + 1)) comparisons and O(k) working storage as an upper bound. Do not fully materialize/sort n items when k is small. |
| Callbacks | Section 10 purity/consumer rules apply; group_by/count_by call each key once per item and propagate E. |
| Size / termination | Checked counts and inherited limits; global grouping or one adjacent run may grow with input. Top-K/global grouping need exhaustion; an infinite equal-key run cannot finish. Bound with take or explicit Source consumers. |

### 11.3 Matching And Splitting

These `std.collections` flows use Iter without collecting input; patterns are finite Array snapshots, positions are element ordinals. Predicate search uses iter.find/position/any/all (section 10.2).

| API | Result | Contract |
|---|---|---|
| `starts_with<T ~ Eq>(items: Iter<T>, prefix: Array<T>)` | `bool ![]` | Stop at mismatch, exhausted input or completed prefix; empty prefix is true without reading items. |
| `find_sequence<T ~ Eq>(items: Iter<T>, pattern: Array<T>)` | `Option<usize> ![]` | First contiguous match's start; stop when found, None at exhaustion. Empty pattern returns Some(0) without reading items. |
| `find_all_sequences<T ~ Eq>(items: Iter<T>, pattern: Array<T>, overlapping: bool = false)` | `Iter<(usize, usize)> ![]` | Emit the leftmost match [start, end), then search from end; with overlapping, search from start + 1. Continue until exhausted. |
| `split_on<T ~ Eq>(items: Iter<T>, separator: T)` | `Iter<Array<T>> ![]` | Split on equal elements; omit separators. |
| `split_when<T>(items: Iter<T>, predicate: T -> bool ![])` | `Iter<Array<T>> ![]` | Split at true elements; pure predicate once per visited item per traversal. |
| `split_sequence<T ~ Eq>(items: Iter<T>, separator: Array<T>)` | `Iter<Array<T>> ![]` | Split at non-overlapping contiguous matches; omit separators. |
| `split_when_collect<T, effect E>(items: Iter<T>, predicate: T -> bool ![E])` | `Array<Array<T>> ![E]` | Eager effectful split_when; section 10.2 ordering/failure rules, no partial result on failure. |

| Boundary | Rule |
|---|---|
| Laziness | Iter-returning calls do not read input at construction; finite-pattern preprocessing is permitted. Reusing an Iter may repeat pure work, not share mutable progress. |
| Empty matches | Empty pattern emits (i, i) once at every element boundary, including 0 and len; overlapping does not change this. Never repeat one zero-width match indefinitely. |
| Segments | All split APIs omit separators and retain leading/trailing/adjacent empties. Empty input yields `[[]]`, except an empty sequence separator emits empty, each input singleton, then empty (`[[], []]` on empty input). |
| Cost | For n visited items and m pattern items: matching takes O(n + m + k) work/equality tests for k matches; O(m) matching state. Splitting additionally stores the current segment/output, not all consumed prefixes. Count iterator/element work separately (section 9.1). |
| Termination | A missing match or unfinished segment on infinite input may not return; use take/limits. Snapshot/copy rules apply; no universal zero-copy Slice result. |
| Domains | Text/bytes APIs may share the matching core, not coordinate contracts: std.text retains UTF-8 byte positions, scalar-boundary empty matches and Unicode rules. Source<T, E> remains an explicit effectful cursor, never an implicit pure Iter. |

```etas
let pattern = [2, 3];
let a = std.collections.find_sequence([1, 2, 3].iter(), pattern);
let b = std.collections.find_sequence((1 :: 2 :: 3 :: []).iter(), pattern);
// Both are Some(1); neither input is collected into an array.
```

## 12. Option And Result APIs

These are ordinary value combinators in `std.option` / `std.result`. They do
not redefine `?`, whose sole error-capture rule remains `Error<E>` to
`Result<T, E>`. Callback effects are inferred/preserved through `effect E`;
only the selected branch executes a callback. Unless shown otherwise the row
is `![]`. Each operation is `O(1)` plus callback/value-copy work.

| Owner / API | Return Type | Contract |
|---|---|---|
| `opt.is_some()`, `is_none()` | `bool` | Inspect the variant. |
| `opt.unwrap()` | `T` | `Some` payload; `None` calls non-returning `abort`. It is not an error handler or Result conversion. |
| `opt.unwrap_or(default: T)` | `T` | Payload or supplied value; ordinary eager argument evaluation applies. |
| `opt.unwrap_or_else<effect E>(fallback: () -> T ![E])` | `T ![E]` | Evaluate fallback only on `None`. |
| `opt.map<U, effect E>(f: T -> U ![E])` | `Option<U> ![E]` | Transform only `Some`. |
| `opt.and_then<U, effect E>(f: T -> Option<U> ![E])` | `Option<U> ![E]` | Bind only `Some`; do not introduce a nested Option. |
| `opt.filter<effect E>(predicate: T -> bool ![E])` | `Option<T> ![E]` | Keep `Some` only if its predicate succeeds. |
| `opt.or_else<effect E>(fallback: () -> Option<T> ![E])` | `Option<T> ![E]` | Call fallback only on `None`. |
| `opt.ok_or<F>(error: F)` | `Result<T, F>` | `Some` becomes `Ok`; `None` becomes `Err`. Error data is an eagerly evaluated argument. |
| `opt.ok_or_else<F, effect E>(error: () -> F ![E])` | `Result<T, F> ![E]` | Construct error data only on `None`. |
| `opt.zip<U>(other: Option<U>)` | `Option<(T, U)>` | `Some` only when both inputs are `Some`; argument evaluation is eager. |
| `opt.flatten()` | `Option<T>` | Flatten `Option<Option<T>>`; either None yields None. |
| `opt.transpose()` | `Result<Option<T>, F>` | From `Option<Result<T, F>>`: None maps to Ok(None), Some(Ok(v)) to Ok(Some(v)), Some(Err(e)) to Err(e). |
| `result.is_ok()`, `is_err()` | `bool` | Inspect the variant. |
| `result.unwrap()` | `T` | `Ok` payload; `Err` calls `abort`; it does not re-perform `Error<F>`. |
| `result.unwrap_or(default: T)` | `T` | Payload or supplied value; argument evaluation is eager. |
| `result.unwrap_or_else<effect E>(fallback: F -> T ![E])` | `T ![E]` | Call fallback with error data only on `Err`. |
| `result.map<U, effect E>(f: T -> U ![E])` | `Result<U, F> ![E]` | Transform only `Ok`; preserve `Err`. |
| `result.map_err<G, effect E>(f: F -> G ![E])` | `Result<T, G> ![E]` | Transform only `Err`; preserve `Ok`. |
| `result.and_then<U, effect E>(f: T -> Result<U, F> ![E])` | `Result<U, F> ![E]` | Bind only `Ok`. |
| `result.or_else<G, effect E>(f: F -> Result<T, G> ![E])` | `Result<T, G> ![E]` | Recover only `Err`. |
| `result.ok()`, `err()` | `Option<T>`, `Option<F>` respectively | Keep the selected payload or return `None`. |
| `result.flatten()` | `Result<T, F>` | Flatten `Result<Result<T, F>, F>`, preserving the first Err. |
| `result.transpose()` | `Option<Result<T, F>>` | From `Result<Option<T>, F>`: Ok(None) maps to None, Ok(Some(v)) to Some(Ok(v)), Err(e) to Some(Err(e)). |

`Some`/`None` and `Ok`/`Err` remain the existing enum constructors. Empty
escaping rows do not imply that `unwrap` returns on every input or that a
callback is non-suspending. Lazy fallback APIs must not evaluate the unselected
branch, and must retain its checked may-effect upper bound in the callable's
contract without pretending that it executed.

## 13. Time And Randomness

### 13.1 Time Values And Arithmetic

`std.runtime.time` owns `Duration { millis: u128 }` (zero allowed, also used by `WallTime`), `Time { unix_millis: i128 }` (UTC, signed from 1970-01-01T00:00:00Z), opaque `Instant` (one monotonic clock domain/run) and enum `TimeError` with `Overflow`, `InvalidOrder`, `ClockMismatch`, `Unavailable`, `Host(string)`.

| `std.runtime.time` API | Result | Contract |
|---|---|---|
| `Duration::from_millis(value: u128)` | `Duration ![]` | Exact. |
| `Duration::from_seconds(value: u128)` | `Result<Duration, TimeError> ![]` | Checked ×1000. |
| `duration.as_millis()`, `as_seconds()` | `u128 ![]` | Milliseconds / whole seconds rounded down. |
| `duration.checked_add(other: Duration)`, `checked_sub(other: Duration)`, `checked_mul(factor: u128)` | `Result<Duration, TimeError> ![]` | Negative differences give InvalidOrder. Excess gives Overflow. |
| `time.checked_add(duration: Duration)`, `checked_sub(duration: Duration)` | `Result<Time, TimeError> ![]` | Exact or Overflow. |
| `time.since(earlier: Time)`, `instant.since(earlier: Instant)` | `Result<Duration, TimeError> ![]` | Reject reversed order (InvalidOrder). Instants also require matching clock domains (ClockMismatch). |
| `now()` | `Time ![Error<TimeError>]` | `Clock::now` may go backwards. |
| `monotonic()` | `Instant ![Error<TimeError>]` | `Clock::monotonic` never decreases within a domain. |
| `elapsed(start: Instant)` | `Duration ![Error<TimeError>]` | Read monotonic time, then apply `since(start)` and raise any error. |
| `sleep(duration: Duration)` | `unit ![Error<TimeError>]` | Zero completes locally without guaranteed yield. Otherwise `Clock::sleep` suspends only this task. |

Replay uses recorded clock observations and wake decisions. Instants cannot be serialized or reconstructed from wall time. Deadlines use monotonic time. Waits may finish late, never early except on cancellation. Local limits only shorten parent deadlines. Progress and retries never reset budgets. Cancellation unwinds even if an adapter error is caught.

#### Calendar and timestamp conversions

`std.time` re-exports the four runtime types unchanged. Its conversions are pure (`![]`), independent of host clocks, locale and timezone data. Opaque `Date` uses the proleptic Gregorian calendar, years 0001–9999. `CalendarError` variants are `InvalidFormat`, `InvalidDate`, `InvalidTime`, `InvalidOffset` and `OutOfRange` (year outside this range, including after UTC conversion).

| `std.time` API | Result | Contract |
|---|---|---|
| `Date::new(year: u16, month: u8, day: u8)` | `Result<Date, CalendarError>` | Validate month and day, including leap years. |
| `date.year()`, `date.month()`, `date.day()` | `u16`, `u8`, `u8` | One-based fields. |
| `parse_iso8601(text: string)`, `date_utc(time: Time)` | `Result<Date, CalendarError>` | ISO 8601 date profile `YYYY-MM-DD` or UTC date of timestamp. |
| `format_iso8601(date: Date)`, `midnight_utc(date: Date)` | `string`, `Time` | Same date profile or start of UTC day. |
| `from_unix_millis(ms: i128)`, `to_unix_millis(time: Time)` | `Time`, `i128` | Exact over the full timestamp range. |
| `from_unix_seconds(s: i128)` | `Result<Time, TimeError>` | Checked ×1000, else Overflow. |
| `to_unix_seconds(time: Time)` | `i128` | Floor, so −1 ms gives −1 s. |
| `parse_rfc3339(text: string)` | `Result<Time, CalendarError>` | Apply explicit offset and normalize to UTC. |
| `format_rfc3339(time: Time)` | `Result<string, CalendarError>` | UTC `YYYY-MM-DDTHH:MM:SS.sssZ`. |

Both profiles consume the entire ASCII input. The RFC 3339 profile requires the date, uppercase `T`, a time from `00:00:00` through `23:59:59`, an optional fraction (dot and 1–3 digits, right-padded to milliseconds), then `Z` or a signed offset `±HH:MM` through 23:59. Malformed syntax or excess precision gives InvalidFormat. Reject invalid calendar fields (InvalidDate), invalid clock fields including leap seconds (InvalidTime), and out-of-range or unknown (`-00:00`) offsets (InvalidOffset).

For example, `1970-01-01T00:59:59.999+01:00` denotes −1 Unix millisecond and formats as `1969-12-31T23:59:59.999Z`.

### 13.2 Seeded And Secure Randomness

`std.random` separates deterministic value computation from external entropy.
`Rng` is a value-semantic, non-cryptographic generator; copying it copies its
sequence position, not a shared mutable source.

| Public Type / Action | Definition / Invariant |
|---|---|
| `Rng` | Opaque ordinary value holding algorithm/version and state; no live host resource. |
| `RandomError` | Enum: `InvalidRange`, `Unavailable`, `Host(string)`. |
| `Random::entropy(count: usize) -> bytes` | Standard action for protected platform entropy. It is not a Time or Secret action, and adds no source keyword. |

| `std.random` API | Result | Contract |
|---|---|---|
| `Rng::new(seed: u64)` | `Rng ![]` | Deterministic seed initialization; no implicit clock/entropy request. |
| `rng.next_u64()` | `(Rng, u64) ![]` | Return successor state and the next 64-bit pseudorandom word. |
| `rng.next_f64()` | `(Rng, f64) ![]` | Uniform choice from the 53-bit grid in [0, 1); never one. |
| `rng.int_range<I ~ std.math.Integer>(lower: I, upper: I)` | `Result<(Rng, I), RandomError> ![]` | Uniform half-open interval by rejection sampling; reject `lower >= upper`. Do not use biased modulo reduction. |
| `rng.choose<T>(values: Array<T>)` | `(Rng, Option<T>) ![]` | Uniform index; empty input returns unchanged state and `None`. |
| `rng.shuffle<T>(values: Array<T>)` | `(Rng, Array<T>) ![]` | Value-preserving unbiased permutation; preserve original input; linear swaps/draws in expectation. |
| `secure_bytes(count: usize)` | `bytes ![Error<RandomError>]` | Request/default-handle `Random::entropy`; exact byte count from the platform cryptographic source, or failure. Zero returns empty without requesting entropy. |

| Randomness Boundary | Rule |
|---|---|
| Seeded reproducibility | Algorithm/version and output test vectors are part of the std compatibility profile; no host-random implementation substitution. Preserve successor state explicitly. |
| Concurrency | Sharing the same Rng value repeats its stream. No implicit independent stream splitting or hidden mutable global generator. |
| Security | Rng is not for keys/tokens. Secure entropy must fail closed when unavailable, never fall back to Rng, timestamps or predictable data. |
| Data versus secrecy | Returned bytes are ordinary data, not an automatic `Secret` wrapper or permission to disclose a secret. Applications remain responsible for their use and exposure. |
| Trace / replay | Entropy is a nondeterministic requested action. Sensitive payload capture follows protected trace storage; replay needs retained authorized bytes or reports unavailable replay, never silently draws new bytes. |
| Bounds | All draws/allocations obey inherited limits; rejection sampling is not exempt from cancellation/budget checks. |

## 14. Managed Resource Lifecycles

### 14.1 Scope And Cleanup

`std.resource.scope` is a compiler-recognized std flow for managed cleanup, not a new keyword or general shared-reference feature.

| Public Type / API | Result / Definition | Contract |
|---|---|---|
| `CleanupFailure` | Record: `resource_kind: string`, `code: string`, `message: string` | Redacted diagnostic; no resource or authority. |
| `ResourceError` | Enum: `CleanupFailed(Array<CleanupFailure>)` | Cleanup failures after normal completion. |
| `std.resource.scope<R, effect E>(body: () -> R ![E])` | `R ![E, Error<ResourceError>]` | Fresh owner; run body, join children, release resources, then return. |

| Lifecycle Boundary | Required Behavior |
|---|---|
| Registration | Register before exposing a handle with the nearest resource scope, otherwise the task/root owner. Clean partial acquisitions; helper returns do not end ownership. |
| Escape | No owned handle escapes through R, closures, handlers or outer bindings. Preserve owner summaries; reject unknown external escape. Ordinary data may escape. |
| Existing handles | Borrowing an outer resource neither transfers ownership nor closes it on inner exit. |
| Alias | Copies share resource identity and access rules; closure invalidates all aliases. |
| Release order | Children finish/cancel first; release in reverse acquisition order respecting dependencies. Explicit release is not repeated. |
| Wrapping | TLS admission atomically transfers TCP ownership and invalidates raw aliases. Handshake failure closes it; pre-admission validation/Busy leaves it unchanged. |
| Normal return | Release everything; cleanup failure raises `ResourceError::CleanupFailed`. |
| Failure / finish / cancellation | Preserve the primary outcome, continue cleanup and attach cleanup failures as trace diagnostics. |
| Authority | Recheck actions/provenance/specs; deny unauthorized remote flush/protocol work but still dispose locally and record denial. |
| Observability | Scope summaries include requested close/flush actions and failures, including implicit cleanup. |
| Limits | Bounded cleanup allowance, not renewed application budget; forced termination promises neither remote cleanup nor durability. |
| Extension | Standard release registration is checked; naming a library method `close` cannot forge ownership/evidence. |

### 14.2 Stream And Transport Values

| Type | Public Contract |
|---|---|
| `std.stream.ByteLimit`, `Timeout` | Record `{ bytes: usize }` (zero allowed) and alias of `std.runtime.time.Duration`. None preserves parent deadlines. |
| `std.net.tcp.Host` | Opaque hostname/IP re-exported by `std.tls`. `Host::parse(text: string) -> Result<Host, NetworkError> ![]` rejects empty input, schemes, paths and embedded ports without DNS. `to_string() -> string ![]` gives canonical spelling. |
| `std.net.tcp.Port` | Opaque. `Port::new(value: u16) -> Result<Port, NetworkError> ![]` accepts 1..65535. `value() -> u16 ![]`. |
| `std.net.tcp.NetworkError`, `std.tls.TlsError` | Distinct `{ code: string, message: string }` records with redacted messages. Stable TCP codes are invalid_input, resolve_failed, refused, timed_out, unavailable, host. TLS uses invalid_config, busy, certificate, hostname, protocol, timed_out, host. |
| `TcpOptions` | `{ timeout: Option<Timeout>, nodelay: bool }`. Connect defaults to `DefaultTcpOptions` (None, true). |
| `TlsVersion`, `TlsTrust` | Enums `V12, V13` and `Platform, Bundle(bytes)`. Bundles contain only public trust anchors. |
| `TlsConfig` | `{ timeout: Option<Timeout>, minimum: TlsVersion, trust: TlsTrust, alpn: Array<string> }`. Handshake defaults to `DefaultTlsConfig` (None, V12, Platform, []). |

DNS plus connect and the TLS handshake each have one timeout within the parent deadline. Verify the certificate chain and server identity. Empty ALPN promises no protocol. Unsupported requested negotiation raises `TlsError`. Never fall back to plaintext.

These `std.stream` flows expose `![Error<StreamError>]`.

| API | Result | Action and contract |
|---|---|---|
| `read_exact<S ~ ByteStream>(stream: S, count: usize, timeout: Option<Timeout> = None)` | `bytes` | `Stream::read<S>` until count or UnexpectedEof. Zero checks open/readable without consuming input. |
| `write_all<S ~ ByteStream>(stream: S, body: bytes, timeout: Option<Timeout> = None)` | `unit` | `Stream::write<S>` for the entire body. |
| `flush<S ~ ByteStream>(stream: S, timeout: Option<Timeout> = None)` | `unit` | `Stream::flush<S>` drains adapter buffers without promising receipt or durability. |

`ByteStream` grants neither access modes nor casts. Mode violations raise `StreamError::UnsupportedOperation`.

- Across aliases, admit one reader and one writer for TCP/TLS (caller orders protocol), one operation for a file cursor. Reject conflicts atomically with Busy. Separate opens have independent cursors under the same region checks.
- Hold each slot and deadline across all chunks, including `read_until_limit`. Failure leaves partial progress intact. Unwind releases slots and preserves cancellation.
- Close atomically, wake waiters and release once. Repeated close succeeds, never Busy. No late I/O success. TLS upgrade requires idle I/O and follows §14.1.
- Never auto-parallelize known conflicts or globally serialize distinct resources. Guard explicit overlap at runtime and trace admission order.

### 14.3 Filesystem Lifecycle And Bounded Operations

`std.fs` and `std.runtime.error` re-export the same [std.io.IOError](03-agents-tools-prompts-memory.md#24-standard-io), including Busy. In these `std.fs` tables, each flow binds `R ~ Region` and **P** abbreviates `WorkspacePath<R>`. Every lookup or mutation rechecks region containment, including during traversal, symlink resolution and rename races. See [filesystem actions](06-effect-system-and-inference.md#11-minimal-standard-actions).

#### Relative paths

`path<R>` uses `/` separators. Empty input, absolute paths, drive prefixes,
backslashes, NUL and `..` components give `InvalidInput`. Collapse repeated
separators and remove `.` components without trimming names. An empty
component list denotes the region root. These lexical operations preserve R,
request no actions and grant no authority.

| API | Result | Contract |
|---|---|---|
| `join(base: P, relative: string)` | `Result<P, IOError> ![]` | Validate the suffix independently with `path<R>` before appending. Dot keeps base. |
| `parent(path: P)` | `Option<P> ![]` | Remove the last component. Root has no parent. |
| `file_name(path: P)` | `Option<string> ![]` | Last component or None at root. |
| `extension(path: P)` | `Option<string> ![]` | Nonempty suffix after the final noninitial dot of the file name. None for root, `.env` or `a.`. |
| `components(path: P)` | `Array<string> ![]` | Normalized names from root to leaf. Empty at root. |

#### Files and directories

Flows in this table expose `![Error<IOError>]`. Compositions retain the underlying requested actions and grants. Both `list` and `list_limited` return direct children ordered by ascending UTF-8 bytes of their region-relative names.

| API | Result | Actions and contract |
|---|---|---|
| `open(path: P, mode: FileMode)` | `FileStream<R>` | One `Fs::open<R>`. Opaque `ByteStream` with §14.1 ownership and region provenance even after type erasure. |
| `read_bytes_limited(path: P, max_bytes: usize)` | `bytes` | `Fs::read<R>` enforces an inclusive cap during I/O despite stat races. Excess raises LimitExceeded without truncation. |
| `read_text(path: P)`, `read_text_limited(path: P, max_bytes: usize)` | `string` | Call `read_bytes` or `read_bytes_limited` before strict `std.codec.text` UTF-8 decoding. Invalid input raises `IOError::InvalidUtf8`. Preserve BOM and newlines. |
| `write_text(path: P, text: string)` | `unit` | Call `write_bytes` after UTF-8 encoding. No added BOM or newline translation. |
| `exists(path: P)` | `bool` | Return true if `Fs::stat<R>` succeeds. Only NotFound maps to false. Propagate denials and other failures. No reservation. |
| `copy(source: P, destination: P, max_bytes: usize)` | `unit` | Same region. Complete `read_bytes_limited` before `atomic_replace`. Copy contents only. No write on read failure, no non-atomic fallback. |
| `list_limited(path: P, max_entries: usize, max_bytes: usize)` | `List<P>` | `Fs::list<R>` caps count and total UTF-8 bytes of relative names inclusively. Excess raises LimitExceeded without a partial listing. |
| `create_dir(path: P, recursive: bool = false)` | `unit` | `Fs::create_dir<R>` succeeds if the target already exists as a directory. Other existing targets fail. Nonrecursive creation requires parents. |
| `rename(source: P, destination: P)` | `unit` | `Fs::rename<R>` stays within R without replacement or cross-device fallback. |
| `remove_file(path: P)` | `unit` | `Fs::remove_file<R>` unlinks the file or link itself. Missing raises NotFound. |
| `remove_dir(path: P)` | `unit` | `Fs::remove_dir<R>` accepts empty directories only. Recursive deletion requires explicit checked traversal. |
| `sync(file: FileStream<R>)` | `unit` | `Fs::sync<R>` requests stable storage or raises Unsupported. Close does not sync. Atomic replacement guarantees visibility only. |

`FsStat { is_file: bool, is_dir: bool, len: u64 }` describes the resolved target. Length counts bytes, zero for directories. Report partial or uncertain mutations without automatic retries.

#### Bounded traversal

`walk<R ~ Region>(path: WorkspacePath<R>, max_depth: usize, max_entries: usize, max_bytes: usize) -> std.stream.Source<WorkspacePath<R>, E> ![]` follows [§14.4](#144-effectful-pull-sources). Construction does no I/O. Pulls retain `Fs::list<R>` and `Fs::stat<R>` with residual `E` of `Error<IOError>`.

- Yield descendants in depth-first preorder using listing order. Direct children have depth one. Depth zero yields nothing without lookup. Otherwise start by listing the supplied directory. Never descend beyond the bound.
- Use `list_limited` with remaining totals, charging each listed path once, including buffered siblings. An overrun fails the pull with LimitExceeded even after earlier yields. Closing discards pending work.
- Before descending into a child, use `stat` to check for a directory. In-region links follow target semantics. Distinct paths to the same target count separately, including cycles up to the depth and aggregate limits. Propagate lookup errors. Traversal gives no snapshot guarantee.

#### File open action, handler matching and admission

`std.fs.open` directly performs this `std.effects.Fs` action.

```etas
@default_handler
action open<R ~ std.fs.Region>(path: std.fs.WorkspacePath<R>, mode: std.fs.FileMode)
    -> std.fs.FileStream<R> ![Error<std.io.IOError>];
```

R selects the static region. The nearest matching `Fs::open<R>` arm handles all `FileMode` payloads and may branch, resume an exact-mode handle, finish or fail. Only unmatched requests default automatically. Forwarding preserves checks.

| `FileMode` variant | Required grant in R | Admission |
|---|---|---|
| `Read` | `Fs::read<R>` | Existing file, read-only. |
| `WriteTruncate` | `Fs::write<R>` | Create or truncate. |
| `Append` | `Fs::write<R>` | Create if missing. Each write goes to current end. Multiple writes need not be atomic together. |
| `CreateNew` | `Fs::write<R>` | Atomically create for writing or raise AlreadyExists. |
| `ReadWrite` | Both | Existing file without truncation. Failed admission leaves it untouched. |

- Open alone grants neither right. Denial of open or any required grant overrides broader grants. Check region, target and active policy before opening, changing a file or publishing a handle.
- Summaries require both grants for unknown modes. Runtime checks the actual mode even on direct perform. Trace one open with region, mode, grants and outcome. Grants imply no byte transfer.
- Enforce containment and §14.1 registration before exposure. Handler results preserve identity, region, owner and exact mode. Later I/O rechecks mode, provenance and policy. Handling grants no authority. Preserve denial diagnostics and raise `Error<IOError>` on host failures.

### 14.4 Effectful Pull Sources

`std.stream.Source<T, effect E>` owns an opaque cursor under §14.1. Copies share progress. Serialization and cursor cloning are forbidden. E covers pulling and releasing. G in the table denotes the inferred union of E and callback row F. Consumers drive I/O explicitly, without implicit `Iterable`, `for` or `Iter` conversion.

`SourceError` has variants `Busy`, `Closed`, `InvalidChunkSize(usize)`, `InvalidLineLimit(usize)`, `LineTooLong` and `InvalidUtf8`.

| `std.stream` API / Method | Result Scheme | Contract |
|---|---|---|
| `unfold<S, T, effect E>(state: S, step: S -> (S, Option<T>) ![E], release: S -> unit ![E])` | `Source<T, E> ![]` | Register both callbacks with the active owner. |
| `from_iter<T>(items: Iter<T>)` | `Source<T, E> ![]`, E empty | Adapt lazily. The original iterator stays pure. |
| `chunks<S ~ ByteStream>(stream: S, size: usize, timeout: Option<Timeout> = None)` | `Source<bytes, E> ![Error<SourceError>, Error<StreamError>]` | E contains read/close `Error<StreamError>`. Reject zero size. Yield 1..size bytes until EOF. |
| `lines<S ~ ByteStream>(stream: S, max_line_bytes: usize, timeout: Option<Timeout> = None)` | `Source<string, E> ![Error<SourceError>, Error<StreamError>]` | Same E. Require a positive cap. Decode strict UTF-8. Strip LF/CRLF. Keep empty lines and one final nonempty unterminated line. |
| `source.next()` | `Option<T> ![E, Error<SourceError>]` | Commit successor state before delivery. None means exhaustion. |
| `source.close()` | `unit ![E, Error<SourceError>]` | Dispose once without draining. Repeated close succeeds. |
| `map<U, effect F>(f: T -> U ![F])` | `Source<U, G> ![Error<SourceError>]` | One call per pulled item. |
| `filter<effect F>(predicate: T -> bool ![F])` | `Source<T, G> ![Error<SourceError>]` | Pull until match or EOF under inherited budgets. |
| `take(count: usize)` | `Source<T, E> ![Error<SourceError>]` | Close at bound. Zero disposes without pulling when consumed or closed. |
| `collect(max_items: usize)` | `Array<T> ![E, Error<SourceError>]` | Collect a prefix without probing past the bound. |
| `for_each<effect F>(f: T -> unit ![F], max_items: usize)` | `unit ![E, F, Error<SourceError>]` | Sequential callbacks in input order. |
| `fold<A, effect F>(initial: A, f: (A, T) -> A ![F], max_items: usize)` | `A ![E, F, Error<SourceError>]` | Accumulate in order. External effects persist on failure. |

- Preserve owner, captures, effects, requested actions, defaults and callback facts through imports, containers and adapters. Construction performs no I/O or callbacks. Pull and close expose latent work. Even empty rows forbid duplicating, memoizing or reordering cursor allocation and transfer.
- `chunks` and `lines` take over idle open streams, including close. Raw aliases cannot bypass buffering. `map`, `filter` and `take` likewise transfer cursors. Old views fail Closed. Overlapping pulls fail Busy. Neither admission failure advances or disposes active work.
- Pull only on demand, without detached producers. A timeout covers a whole pull or line within parent deadlines. Count line bytes excluding LF/CRLF. Excess raises LineTooLong. Buffer at most the cap plus bounded lookahead.
- EOF releases once and subsequent pulls return None. Explicit close or step failure leaves Closed. Preserve typed failures, attach cleanup diagnostics and never retry partial reads or callbacks.
- `collect`, `for_each` and `fold` consume at most max_items, then close, including on failure or unwind. Zero closes without pulling. Unconsumed cursors follow owner cleanup. Consumers cannot outlive their scope.
- Concurrent close marks disposal, cancels or wakes a pull and releases its final state once. Late completion cannot deliver data or reopen the cursor. Pull and release may suspend without holding caller `var self` access.

### 14.5 Managed Processes And PTYs

`std.command` re-exports `std.host.command` and sandbox APIs without changing identity. Pipe processes separate stdout/stderr; a PTY merges them with terminal echo. Never substitute pipes for a PTY. Applications encode input and render output.

| API | Default result | Requested action |
|---|---|---|
| `start(command: Command, sandbox: SandboxProfile = DefaultCommandSandbox)` | `CommandHandle ![]` | `Command::start<S>` |
| `process.id()`, `pty.id()` | `string ![]` | None |
| `reconnect(id: string, sandbox: SandboxProfile)` | `CommandHandle ![]` | `Command::reconnect<S>` |
| `reconnect_pty(id: string, sandbox: SandboxProfile)` | `PtyHandle ![Error<PtyError>]` | `Command::reconnect_pty<S>` |

| Reconnection | Contract |
|---|---|
| Identity | An ID names one job and transport in the current runtime execution, not an OS PID, conversation or grant. Never reuse it within that run. |
| Lifetime | Reacquire only while the original owner is live and accessible (section 14.1). No spawn, detach, owner transfer, deadline extension or budget reset. Owner exit invalidates all aliases and IDs; restart or checkpoint restoration cannot revive them. |
| Admission | Both calls require the original sandbox and [current authorization](06-effect-system-and-inference.md#3-command-sandboxing). Unknown, expired, foreign or wrong-kind IDs fail without a handle or side effects on the job. Pipe failures are host boundary failures. For PTYs, empty ID is `invalid_input`; unavailable IDs are `closed`. |
| Continuity | All aliases share pending I/O, one read cursor and terminal outcome. Only unread buffered bytes and subsequent output remain; no replay or silent gaps. Preserve closed stdin on pipes and mode/size on PTYs. A retained completed job permits draining, never restarting. |

| PTY type | Contract |
|---|---|
| `Command` | Reuse argv/env/cwd; reject even empty `with_stdin`. |
| `PtySize` | `{ cols: usize, rows: usize }`, positive and representable, in cells. |
| `PtyHandle` | Private; no raw descriptor, serialization, `close_stdin` or implicit ByteStream conversion. |
| `ExitStatus` | `Code(i32)` or `Signal(i32)`; preserve signals where supported. |
| `PtyEvent` | `Output(bytes)`, `Exited(ExitStatus)`, `Stopped` (explicit termination, not suspension). |
| `PtyError` | `{ code: string, message: string }`, redacted; invalid_input, busy, closed, unsupported, io, output_incomplete, cleanup_failed, permission_denied. |

The following operations retain `![Error<PtyError>]`. Actions take the same arguments, receiver first for methods. `<S>` selects the origin sandbox, `_` if unknown.

| PTY API | Result | Requested action | Contract |
|---|---|---|---|
| `start_pty(command: Command, sandbox: SandboxProfile, size: PtySize)` | `PtyHandle` | `Command::start_pty<S>` | Set size before child execution; Unix controlling terminal on all three descriptors. Section 14.1 governs cleanup. |
| `pty.read(max_bytes: usize)` | `PtyEvent` | `Command::read_pty<S>` | Positive bound; await 1..max_bytes bytes, terminal event or failure. |
| `pty.write(data: bytes)` | `unit` | `Command::write_pty<S>` | Accept all bytes, no newline or processing acknowledgment. Failure may be partial; never auto-resend. |
| `pty.resize(size: PtySize)` | `unit` | `Command::resize_pty<S>` | Resize and notify, not guarantee redraw; distinguish invalid_input/closed/unsupported. |
| `pty.stop()` | `unit` | `Command::stop_pty<S>` | Idempotent; confirm job reclamation without consuming output or waiting for a reader. |

| Boundary | Required behavior |
|---|---|
| Initial mode | Unix: canonical input, echo and signals; child may change them. Document other backends. Honor command env/TERM; never invent capabilities or inherit secrets. |
| Bytes | Ctrl-C follows terminal mode, never implicit stop. No synthetic EOF/half-close. Chunks may split writes, UTF-8, lines or escapes. |
| Concurrency | One reader and one writer across aliases; competing calls fail busy. Both may overlap resize/stop. Stop progresses despite blocked I/O; pending reads retain output/outcome. |
| Buffering | Bounded buffer with backpressure. Cleanup drains under byte/time caps without a consumer; report truncation as output_incomplete. |
| Completion | Drain before reporting exit, stop or I/O failure. Reap owned descendants before Exited. Later stops cannot rewrite the outcome; repeated reads return it immediately without duplicate bytes. Cleanup failure raises cleanup_failed. |
| Cancellation | Clean all owned job groups even without readers. After stop retain bounded output/status until owner exit; writes/resizes fail closed. Local cancellation frees I/O slots without discarding buffered output. Handlers cannot clear parent cancellation or limits. |
| Privacy / replay | Trace identity, action, size, byte counts and outcome. Raw input/output recording requires protected opt-in (echo may expose secrets). Metadata cannot replay contents; never silently re-execute. |
| Conformance | Test pending read plus input/resize, Ctrl-C, tail bytes, alias reconnect, foreign IDs, full-buffer stop and descendant cleanup. |

Platform references: [Unix PTYs](https://man7.org/linux/man-pages/man7/pty.7.html), [terminal modes](https://man7.org/linux/man-pages/man3/termios.3.html), [ConPTY](https://learn.microsoft.com/en-us/windows/console/creating-a-pseudoconsole-session). Backend availability varies.

### 14.6 Current Terminal Sessions

`std.terminal` controls the user's current terminal. For child PTYs, see [Managed Processes And PTYs](#145-managed-processes-and-ptys).

| Public Type | Definition / Contract |
|---|---|
| `std.io.StandardStream` | Enum `Stdin, Stdout, Stderr`; identities, not descriptors/grants. |
| `TerminalTarget` | Enum `Stdio, Controlling`; Stdio requires the same terminal on stdin/stdout. Controlling is explicit, never a redirection fallback. |
| `TerminalSession` | Private scoped handle; aliases share endpoint, decoder, queue, owner and mode snapshot; no serialization. |
| `TerminalSize` | Record `{ cols: usize, rows: usize }`; positive cells as in PtySize; unavailable size errors. |
| `FeatureRequest` / `Support` | Enums `Off, Prefer, Require` / `Supported, Unsupported, Unknown`; Prefer may downgrade, Require needs confirmed support. |
| `MouseMode` | Enum `Buttons, Drag, Motion`; reporting, not gestures. |
| `TerminalModes` | Enum `Suspended` or `Active { raw: bool, alternate_screen: FeatureRequest, cursor_visible: bool, mouse: FeatureRequest, mouse_mode: MouseMode, bracketed_paste: FeatureRequest, focus: FeatureRequest, enhanced_keyboard: FeatureRequest }`. |
| `TerminalOptions` | Record `{ target: TerminalTarget, modes: TerminalModes, escape_timeout: std.runtime.time.Duration, max_event_bytes: usize, max_paste_bytes: usize, max_pending_events: usize }`; positive caps within inherited limits; open requires Active. |
| `TerminalFeature` / `ColorLevel` | Enums `VtOutput, AlternateScreen, MouseButtons, MouseDrag, MouseMotion, BracketedPaste, Focus, EnhancedKeyboard, SynchronizedUpdate` / `Monochrome, Ansi16, Ansi256, TrueColor`. |
| `TerminalCapabilities` | Record `{ support: Map<TerminalFeature, Support>, enabled: Set<TerminalFeature>, color: Option<ColorLevel> }`; missing is unknown; enabled means established, not guaranteed events. |
| `TerminalError` | Enum `NotTerminal, Busy, Closed, Eof, Unsupported, InvalidInput, InvalidUtf8, EventTooLarge, QueueFull, Io(string), RestoreFailed(string), Unconfirmed`; diagnostic strings are redacted. |

Types except StandardStream belong to std.terminal. DefaultTerminalOptions: Stdio, Active raw, hidden cursor, alternate screen Require, mouse Off/Buttons, other optional features Prefer; escape timeout 25 ms, non-paste cap 64 KiB, paste cap 1 MiB, queue cap 256, within budgets. Prefer leaves unconfirmed features disabled. A required feature with no reply raises Unconfirmed, whereas a negative report raises Unsupported. Full-screen drawing may begin after the default open succeeds. Environment hints do not prove support.

Under standard handling, `std.terminal` calls below retain `![Error<TerminalError>]` unless marked. `Terminal` actions match the API without defaults. Sessions and targets are payloads, not selectors.

| API | Result | Requested action / contract |
|---|---|---|
| `std.io.is_terminal(stream: StandardStream)` | `bool ![Error<IOError>]` | `Console::is_terminal`; non-mutating check; redirects return false, inspection failures raise. |
| `std.terminal.open(options: TerminalOptions = DefaultTerminalOptions)` | `TerminalSession` | `Terminal::open`; admit, save modes, register per 14.1 before exposure; roll back partial setup. |
| `std.terminal.close(session: TerminalSession)` | `unit` | `Terminal::close`; idempotently wake waiters, restore and release; report restoration failure. |
| `std.terminal.size(session: TerminalSession)` | `TerminalSize` | `Terminal::size`; query current cells, not pixel/font metrics. |
| `std.terminal.capabilities(session: TerminalSession)` | `TerminalCapabilities` | `Terminal::capabilities`; observed support and enabled modes; no permission grant. |
| `std.terminal.configure(session: TerminalSession, modes: TerminalModes)` | `unit` | `Terminal::configure`; preserve original snapshot. Suspended restores it, pauses decoding/releases active I/O, retaining owner registration. |
| `std.terminal.read_event(session: TerminalSession, timeout: Option<std.runtime.time.Duration> = None)` | `Option<TerminalEvent>` | `Terminal::read_event`; None input waits indefinitely; zero polls. None result means local timeout only, never parent cancellation/deadline; EOF/close/failure raise. |
| `std.terminal.write(session: TerminalSession, data: bytes)` | `unit` | `Terminal::write`; exact bytes to this endpoint, no newline; partial failure is possible, no automatic resend. |
| `std.terminal.flush(session: TerminalSession)` | `unit` | `Terminal::flush`; flush buffers, not proof of display completion or frame atomicity. |
| `std.terminal.with_suspended<R, effect E>(session: TerminalSession, body: () -> R ![E])` | `R ![E, Error<TerminalError>, Error<std.resource.ResourceError>]` | Configure Suspended, run body in fresh resource scope, restore active modes while owner is live, otherwise clean up. Preserve primary failure/attach recovery failures; no extra action/authority. |

Suspended I/O fails Busy; reacquisition can fail on competing ownership. Redraw after resumption; never reactivate cancelled scopes.

| Event / Support Type | Shape / Meaning |
|---|---|
| `TerminalEvent` | Enum `Key(KeyEvent), Mouse(MouseEvent), Paste(string), Resize(TerminalSize), Focus(bool), Unknown(bytes)`; Unknown is bounded unrecognized input, not invalid UTF-8 text. |
| `KeyCode` / `KeyKind` | Enums `Char(char), Enter, Tab, Backspace, Escape, Left, Right, Up, Down, Home, End, PageUp, PageDown, Insert, Delete, Function(u16), Unknown` / `Press, Repeat, Release`. |
| `KeyModifier` | Enum `Shift, Alt, Ctrl, Super, Meta, Hyper, CapsLock, NumLock`; report only available information. |
| `KeyEvent` | Record `{ code: KeyCode, modifiers: Set<KeyModifier>, kind: KeyKind, text: Option<string> }`; multi-scalar committed text may have Unknown key identity. |
| `MouseButton` / `MouseKind` | Enums `Left, Middle, Right, Other(u16)` / `Down, Up, Move, Drag, Scroll { columns: i32, rows: i32 }`; positive scrolling means right/down, not a promise of pixel precision. |
| `MouseEvent` | Record `{ kind: MouseKind, button: Option<MouseButton>, modifiers: Set<KeyModifier>, column: usize, row: usize }`; zero-based cell coordinates, None when button identity is unavailable. |

| Boundary | Required Rule |
|---|---|
| Exclusive use | One active session/reader per endpoint across aliases; competing Console input fails IOError::Busy. Waiting input cannot block output/size/close. Serialize whole session writes; other Etas output shares ordering or fails Busy. Redirect logs; external processes are outside this guarantee. |
| Decoding / bounds | Preserve partial UTF-8/escape/paste across read timeout/cancellation; escape timeout is separate. Invalid/oversized input and queue overflow fail explicitly. Only consecutive resize/motion samples may coalesce; never silently drop keys/buttons/paste. |
| Protocol support | Negotiate reports; never invent unsupported release/repeat/gestures. Legacy paste may be keys; Esc is timing-dependent. Consume query replies internally, not as keys. |
| Configuration failure | Validate first; restore prior active modes on failure. Failed restoration raises RestoreFailed and retains cleanup duties. |
| Lifetime | Return/error/finish/cooperative cancellation restore saved OS modes and undo managed protocol changes. No promise for unknowable prior VT state or SIGKILL/crash. Close interrupts I/O and releases input claims even on failure. |
| Suspension | Atomically pause input, wake pending reads with Busy and preserve queued/partial input; body resources close before reacquisition. No invented suspended-period events. Raw Ctrl-C is a key, not termination; external cancellation persists. |
| Privacy / safety | Protected opt-in raw recording. Paste is data, not execution. Escape untrusted text controls; raw VT output is not a clipboard/security isolation boundary. |
| Animation | Use `Clock` and `Async` for monotonic frame deadlines. There is no `Tick` action. Pass the remaining time to `read_event` and check deadlines even during event bursts. Synchronized updates provide no transaction guarantees. |

Conformance covers redirects, all event kinds, bounds, concurrent I/O, partial decoding/timeouts, ordering and restoration. References: [Crossterm](https://docs.rs/crossterm/latest/crossterm/event/index.html), [keyboard protocols](https://sw.kovidgoyal.net/kitty/keyboard-protocol/), [Windows VT](https://learn.microsoft.com/en-us/windows/console/console-virtual-terminal-sequences).

### 14.7 Scoped Review of Foreground Commands

`std.command.review(commands: Array<Command>) -> bool ![std.effects.Approval]` asks the Host
to review one nonempty list of `Command::run` operations in the default command
sandbox. Run the review and its consumers in the same structured task scope.
The official CLI uses the configured approval mode. In prompt mode it displays
one numbered list with the resolved workspace, argv, environment and stdin of
each command and reads one decision from the terminal. An explicit denial by
any member's policy rejects the batch before a prompt or dispatch.

```etas
let completed = std.task.run((scheduler: std.task.Scheduler) => {
    let status = std.command.Command::new("/usr/bin/git", ["status", "--short"]);
    let diff = std.command.Command::new("/usr/bin/git", ["diff", "--stat"]);
    if !std.command.review([status, diff]) { return false; }
    let first = std.command.run(status);
    let second = std.command.run(diff);
    return first.exit_code == 0 && second.exit_code == 0;
});
```

For interactive applications, keep the session and draft, release the terminal
reader, then call `review`. The CLI reads `yes` to approve the full list.
Reacquire the reader and redraw the same view after either decision. On
approval, run the existing tool scheduler. Bind the preview and execution to the same
workspace with `command.with_cwd`. Handle scope cancellation through the same
terminal cleanup used for individual confirmations.

The Host runtime matches the full command, authority and trace context. Each
matching command consumes one slot. Descendant tasks can share slots inside
the reviewed scope. At dispatch the runtime evaluates policy again. A changed
command, an exhausted slot or a new approval requirement follows the ordinary
admission path. Scope exit and cancellation expire unused permissions.
Each command retains its own result and cancellation behavior. On
`host_request_started` for a reviewed command, the public payload fields
`approval_batch` and `approval_item` identify the review request ID and the
zero-based position in the preview. Match the command's own request ID to
its finish event for the outcome.

### 14.8 Native UI

`import std.ui as ui;` covers windows, input and 2D rendering. Widgets, focus traversal, layout policies, themes and animation logic belong to application libraries.

| Convention | Contract |
|---|---|
| Actions | Names below identify [std.effects](06-effect-system-and-inference.md#11-minimal-standard-actions) actions. Same parameters and result as the API, receiver first, no defaults. Live handles are payloads, not selectors. |
| Rows | Action-backed calls retain `![Error<UiError>]` under default handling unless stated otherwise. Local operations are action-free `![]`. Handling preserves requested actions, ownership, budgets and admission checks. |
| Scope | `ui.run<R, effect E>(body: App -> R ![E]) -> R ![E, Error<UiError>, Error<std.resource.ResourceError>]` wraps `Ui::open_app() -> App`, body and `Ui::close_app(app) -> unit` in [resource cleanup](#141-scope-and-cleanup). No nested loop on the same UI owner. |
| Ownership | Opaque `App`, `Window`, `Image`, `Font` and `TextLayout` belong to the UI task. Only the opaque `Waker` handle may cross to child tasks. No handle escapes its scope, even in a frame. Unreferenced layout and font snapshots need not survive until exit. |
| `UiError` | `Unsupported, Denied, Busy, Closed, WrongOwner, InvalidInput, QueueFull, LimitExceeded, SurfaceLost, Platform(string)`. Redact diagnostics; trace IDs, timing and outcomes, not raw input, text, pixels or transfers by default. |

#### Windows and frame scheduling

| Type | Definition |
|---|---|
| `Point`, `Size`, `Rect` | `{ x: f32, y: f32 }`, `{ width: f32, height: f32 }`, `{ origin: Point, size: Size }`. Finite logical units, top-left origin, down/right positive. `Rect::new(x, y, width, height)` is local. |
| `PixelSize`, `WindowMetrics` | `{ width: u32, height: u32 }`, `{ size: Size, pixels: PixelSize, scale: f32 }`; positive physical pixels per logical unit. |
| `WindowOptions` | `{ title: string, width: f32, height: f32, min: Option<Size>, max: Option<Size>, decorated: bool = true, resizable: bool = true, fullscreen: bool }`. Positive initial size within ordered bounds. |
| `WindowId`, `Monitor` | Opaque ID unique within an app, never authority; monitor snapshot `{ name: string, bounds: Rect, scale: f32, primary: bool }`. |
| `Cursor`, `Appearance` | `Default, Text, Pointer, Crosshair, Move, ResizeX, ResizeY, Hidden`; `Light, Dark, Unknown`. |
| `Capabilities` | `{ ime: bool, pointer_capture: bool, touch: bool, pen: bool, drag_drop: bool, menus: bool, dialogs: bool, accessibility: bool }`. True means supported, not authorized. Unsupported operations fail explicitly. |
| `FrameInfo` | `{ size: Size, scale: f32, time: Instant }`. Use [std.runtime.time](#131-time-values-and-arithmetic) Instant and Duration for frame times and waits. |

| API | Result | Requested action / contract |
|---|---|---|
| `app.capabilities()`, `app.monitors()`, `app.appearance()` | `Capabilities`, `Array<Monitor>`, `Appearance` | `Ui::capabilities`, `Ui::monitors`, `Ui::appearance` |
| `app.open_window(options: WindowOptions)` | `Window` | `Ui::open_window`; register before exposure. |
| `window.id()`, `window.metrics()` | `WindowId`, `WindowMetrics` | Local ID; `Ui::metrics` queries actual geometry. |
| `window.configure(options: WindowOptions)`, `window.set_cursor(cursor: Cursor)` | `unit` | `Ui::configure`, `Ui::set_cursor`; requested size may differ from actual. |
| `window.capture_pointer(id: u64)`, `window.release_pointer(id: u64)` | `unit` | `Ui::capture_pointer`, `Ui::release_pointer`; active pointer only. Loss of capture signals cancellation. |
| `window.close()` | `unit` | `Ui::close_window`; idempotent. A close request can be declined; destruction is final. |
| `window.request_frame()`, `window.request_frame_at(time: Instant)` | `unit` | `Ui::request_frame`, `Ui::request_frame_at`; coalesce per window, earliest deadline wins. One-shot, no fixed rate. Exposure or resize may also request redraw. |
| `app.next_event(timeout: Option<Duration> = None)` | `Option<AppEvent>` | `Ui::next_event`; suspend the task, not the platform event pump. None input waits, zero polls. None result means local timeout only, never cancellation or closure. |
| `app.waker()`, `waker.wake()` | `Waker`, `unit` | Local scoped handle; `Ui::wake` leaves a pending Wake even before a wait. Coalesce until consumed. Send data via a [bounded channel](16-concurrency.md#118-scoped-message-channels) before waking. |

#### Input and events

| Type / API | Definition or contract |
|---|---|
| `AppEvent` | `{ window: Option<WindowId>, kind: Event }`; only Wake and AppearanceChanged omit the ID. |
| `Event` | `Key(KeyEvent), Pointer(PointerEvent), Scroll(ScrollEvent), TextInput(string), Composition(CompositionEvent), Resize(WindowMetrics), Focus(bool), Frame(FrameInfo), Drop(DropEvent), Menu(u64), Accessibility(AccessibilityAction), CloseRequested, Destroyed, Wake, AppearanceChanged(Appearance)`. |
| `KeyEvent` | `{ physical: Option<u32>, logical: string, modifiers: Set<KeyModifier>, kind: KeyKind }`. Re-export [KeyKind, KeyModifier and MouseButton](#146-current-terminal-sessions). Never synthesize text from key events. |
| `PointerEvent` | `{ id: u64, device: PointerDevice, phase: PointerPhase, at: Point, button: Option<MouseButton>, pressure: Option<f32>, modifiers: Set<KeyModifier> }`. Devices `Mouse, Touch, Pen`; phases `Enter, Down, Move, Up, Leave, Cancel`; pressure in [0,1]. |
| `ScrollEvent` | `{ at: Point, delta: Point, unit: ScrollUnit, modifiers: Set<KeyModifier> }`; `Pixels` (logical) or `Lines`. |
| `CompositionEvent` | `Start, Preedit(string, Option<Range<usize>>), Commit(string), Cancel`. Preedit selection is relative to provisional text. Insert a commit once; no duplicate TextInput. |
| `window.set_ime(options: ImeOptions) -> unit` | `Ui::set_ime`; `{ enabled: bool, caret: Rect, surrounding: Option<string>, selection: Option<Range<usize>>, secure: bool }`. Selection indexes surrounding text; omit both for secure input. |
| Delivery | Preserve per-window order. Bound queues; coalesce consecutive motion/resize samples, never silently drop keys, commits or button transitions. Report overflow. |

#### Drawing and images

| Value type | Shape / local constructors |
|---|---|
| `Color`, `Paint` | `{ r: u8, g: u8, b: u8, a: u8 }` straight-alpha sRGB; `Color::white()`, `Color::blue()`. `Paint::solid(color: Color) -> Paint`. |
| `Path`, `Segment`, `Stroke` | `Array<Segment>` of `Move(Point), Line(Point), Quad(Point, Point), Cubic(Point, Point, Point), Close`; stroke `{ paint: Paint, width: f32 }`. |
| `Transform`, `Layer` | Affine `{ a: f32, b: f32, c: f32, d: f32, tx: f32, ty: f32 }` maps to `(ax+cy+tx, bx+dy+ty)`; layer `{ opacity: f32, blend: Blend }`, opacity in [0,1], `SourceOver, Multiply, Screen`. |
| `Mesh`, `Vertex` | `{ vertices: Array<Vertex>, indices: Array<u32>, texture: Option<Image> }`; in-range index triples, vertex `{ at: Point, uv: Point, color: Color }`, normalized UV. |
| `ImageData`, `PixelRect` | `{ size: PixelSize, rgba: bytes }` tightly packed RGBA8 rows, top first; `{ x: u32, y: u32, size: PixelSize }`. |
| `Frame`, `DrawOp` | Inspectable value `{ size: Size, ops: Array<DrawOp> }`. `Frame::new(size: Size)` starts empty. Each local `var self` method below appends one enum variant with the listed arguments and returns `unit`. |

| Local frame methods | DrawOp variants in order |
|---|---|
| `clear(color: Color)`, `fill_rect(rect: Rect, paint: Paint)` | `Clear`, `FillRect` |
| `fill_path(path: Path, paint: Paint)`, `stroke_path(path: Path, style: Stroke)` | `FillPath` (nonzero winding), `StrokePath` |
| `draw_image(image: Image, src: PixelRect, dst: Rect)`, `draw_mesh(mesh: Mesh)` | `DrawImage`, `DrawMesh` |
| `draw_text(layout: TextLayout, at: Point)` | `DrawText` at the layout's top left |
| `push_clip(path: Path)`, `push_transform(matrix: Transform)`, `push_layer(options: Layer)`, `pop()` | `PushClip`, `PushTransform`, `PushLayer`, `Pop` restore in LIFO order |

| API | Result | Requested action / contract |
|---|---|---|
| `app.create_image(data: ImageData)`, `image.update(region: PixelRect, data: ImageData)` | `Image`, `unit` | `Ui::create_image`, `Ui::update_image`; check dimensions, byte count, budget and region bounds. |
| `image.close()` | `unit` | `Ui::close_image`; idempotent. Updates and release cannot change already submitted frames. |
| `window.present(frame: Frame)` | `unit` | One `Ui::present` per submission. Validate geometry, stack balance, ownership and limits before drawing in order. No callbacks or implicit I/O. Success means accepted, not displayed. On size mismatch or surface loss raise SurfaceLost; the caller requests a fresh frame. |

#### Fonts and text

| Type | Definition |
|---|---|
| `TextStyle` | `{ fonts: Array<Font>, size: f32, color: Color, line_height: Option<f32> }`; positive logical size, ordered fallback, then platform fallback. |
| `TextConstraints` | `{ width: Option<f32>, wrap: bool, direction: Direction }`; `Auto, Ltr, Rtl`. |
| `TextPosition` | `{ offset: usize, affinity: Affinity }`; `Upstream, Downstream` distinguish visual caret positions. [UTF-8 byte offsets](#12-positions-and-ranges), half-open ranges, grapheme boundaries for carets and selections. |
| `TextLine`, `Glyph` | `{ range: Range<usize>, bounds: Rect, baseline: f32 }`; `{ font: Font, id: u32, cluster: Range<usize>, at: Point, advance: Point }`. |

| API | Result | Action / contract |
|---|---|---|
| `app.fonts()`, `app.load_font(data: bytes)` | `Array<Font>`, `Font` | `Ui::fonts`, `Ui::load_font`; system discovery vs checked in-memory font data. |
| `font.name()` | `string` | Local family name. |
| `app.layout_text(text: string, style: TextStyle, constraints: TextConstraints)` | `TextLayout` | `Ui::layout_text`; immutable snapshot of shaping, fallback, bidirectional ordering and line breaking. |
| `layout.size()`, `layout.lines()`, `layout.glyphs()` | `Size`, `Array<TextLine>`, `Array<Glyph>` | Local, layout-relative; drawing and measurement use the same snapshot. |
| `layout.hit_test(at: Point)` | `TextPosition` | Local nearest caret. |
| `layout.caret_rect(pos: TextPosition)`, `layout.selection_rects(range: Range<usize>)` | `Option<Rect>`, `Option<Array<Rect>>` | Local; None for invalid positions/ranges. Allow disjoint rectangles within a line. |

#### Platform integration

| Type | Definition |
|---|---|
| `TransferData`, `DropEvent` | Bounded `Map<string, bytes>` keyed by MIME type; `{ at: Point, data: TransferData }`. Data and paths confer no file access. |
| `FileDialog`, `NotificationOptions` | `{ title: string, extensions: Array<string>, suggested_name: Option<string> }`; `{ title: string, body: string }`. |
| `MenuItem` | `{ id: u64, label: string, enabled: bool = true, children: Array<MenuItem> }`; unique IDs within each window menu. |
| `AccessibilityUpdate` | `{ root: u64, focus: Option<u64>, changed: Array<AccessibleNode>, removed: Array<u64> }`. Apply atomically to a valid rooted tree. |
| `AccessibleNode`, `AccessibilityAction` | `{ id: u64, role: string, label: string, value: Option<string>, bounds: Rect, children: Array<u64>, actions: Set<string> }`; `{ id: u64, action: string, value: Option<string> }`. Never publish secret field contents. |

| API | Result | Requested action / contract |
|---|---|---|
| `window.start_drag(data: TransferData)` | `unit` | `Ui::start_drag`; export only the supplied representations. |
| `window.set_menu(items: Array<MenuItem>)`, `window.update_accessibility(delta: AccessibilityUpdate)` | `unit` | `Ui::set_menu`, `Ui::update_accessibility`; dispatch selections and accessibility requests through events, not callbacks. |
| `app.open_file_dialog<R ~ Region>(root: WorkspacePath<R>, options: FileDialog)`, `app.save_file_dialog<R ~ Region>(root: WorkspacePath<R>, options: FileDialog)` | `Option<WorkspacePath<R>>` | `Ui::open_file_dialog<R>`, `Ui::save_file_dialog<R>`; None on user cancellation. Check containment; selection neither opens nor creates a file. [Filesystem checks](#143-filesystem-lifecycle-and-bounded-operations) still apply. |
| `app.notify(options: NotificationOptions)` | `unit` | `Notification::show`; separate from Ui. |

`std.host.clipboard` retains its explicit `Result` API. `ClipboardError` is `Unavailable, Denied, ReadFailed, WriteFailed, InvalidData, LimitExceeded`. No clipboard permission follows from focus, paste shortcuts or drag events.

| Clipboard API | Result under standard handling | Requested action |
|---|---|---|
| `read_text()`, `read(mime: string)` | `Result<Option<string>, ClipboardError> ![]`, `Result<Option<bytes>, ClipboardError> ![]` | `Clipboard::read_text`, `Clipboard::read`; None only for absent format. |
| `write_text(text: string)`, `write(data: std.ui.TransferData)` | `Result<unit, ClipboardError> ![]` | `Clipboard::write_text`, `Clipboard::write`; text or a set of formats for one item. |

## 15. Persistent Stores And Session Publication

### 15.1 Shared Storage Types

`std.memory` owns the types below. Public records are data; constructing a
version, cursor, operation reference or receipt never creates backend evidence.
The backend validates binding, generation, schema and retained operation state.

| Public Type | Shape / Contract |
|---|---|
| `MemoryRegion<S>`, `Store<K, V>` | Declarative schema/store handles with checked stable region provenance; not in-memory Map values. |
| `MemoryVersion`, `MemoryTombstone`, `MemoryCursor` | Opaque token values. Versions/tombstones belong to one key/generation; cursors to one store/query snapshot. |
| `MemoryEntry<K, V>` | Record `{ key: K, value: V, version: MemoryVersion }`. |
| `MemoryPage<K, V>` | Record `{ entries: List<MemoryEntry<K, V>>, cursor: Option<MemoryCursor> }`. |
| `StorageOperationRef` | Record `{ key: string, fingerprint: string }`; one operation identity bound to one exact request. |
| `StorageError` | Record `{ code: string, message: string, operation: Option<StorageOperationRef> }`; stable codes below, redacted explanatory message. |
| `WriteCondition` | Enum `Any`, `Missing`, `Exists`, `Match(MemoryVersion)`. |
| `MemoryWriteIntent<K, V>` | Immutable prepared mutation plus operation reference and receiver provenance; preparing does not publish a write. |
| `MemoryWriteTarget<K>` | Record `{ region: string, store: Array<string>, schema_fingerprint: Option<string>, key: K }`. |
| `MemoryWriteChange` | Enum `Written(MemoryVersion)`, `Deleted(MemoryTombstone)`. |
| `MemoryWriteReceipt<K>` | Record `{ operation: StorageOperationRef, target: MemoryWriteTarget<K>, change: MemoryWriteChange, durability: StorageDurability }`. |
| `StorageDurability` | Portable enum `Volatile`, `Durable`. Durable means stable storage under the backend's documented failure model, not immunity to all failures. Backend labels such as SQLite modes are metadata, not portable guarantees. |
| `MemoryWriteRejection` | Enum `ConditionConflict(Option<MemoryVersion>, Option<MemoryVersion>)`, `Rejected(StorageError)`, `Unchanged`. Conflict payloads are expected/actual versions. |
| `WriteOutcome<A, B>` | Enum `Committed(A)`, `NotCommitted(StorageOperationRef, B)`, `Unknown(StorageOperationRef)`. |
| `ConfirmedOutcome<A, B>` | Enum `Committed(A)`, `NotCommitted(StorageOperationRef, B)`; no uncertain variant. |
| `ReconcileResult<A, B>` | Enum `Found(ConfirmedOutcome<A, B>)`, `Unresolved`, `Expired`. Expired does not prove non-commit. |

| `code` on `StorageError` | Meaning |
|---|---|
| `invalid_request`, `unsupported` | Invalid option/token/query or an unsupported backend operation. |
| `schema_mismatch`, `invalid_cursor` | Stored schema incompatible with the checked binding, or stale/foreign cursor. |
| `condition_conflict`, `rejected` | Convenience mutation did not satisfy its declared condition or was otherwise confirmed rejected. |
| `outcome_unknown` | A convenience write may have committed; `operation` must be Some for reconciliation. |
| `unavailable`, `timed_out`, `host` | Backend failure; use an uncertain outcome instead if commitment cannot be ruled out. |
| `limit_exceeded`, `measure_unavailable` | Explicit API data bound exceeded or required selection measurement unavailable. Exhausting an enclosing execution budget instead ends that scope and delivers BudgetExceeded outside its boundary; it is not a StorageError. |

### 15.2 Store APIs

In this table `R` denotes the receiver's checked persistent place, not a new
type argument. Standard handlers leave the shown error rows while requested
Memory actions retain that place. K must satisfy `StorageKey`, V must satisfy
`StorageData`, and both need the codecs in section 15.5. Encoding failure is not
silently converted into missing data.

| API | Result | Requested Action / Contract |
|---|---|---|
| `std.memory.region<S>(stable_id: string, store: string)` | `MemoryRegion<S> ![]` | Declare a binding; no connection or mutation at module initialization. Schema/store identity must resolve in deployment metadata. |
| `std.memory.version(token: string)` | `MemoryVersion ![]` | Reconstruct token data only; backend validation remains mandatory. |
| `store.get(key: K)` | `Option<V> ![Error<StorageError>]` | `Memory::read<R>`; None only for absent key, never backend failure. |
| `get_entry(key: K)` | `Option<MemoryEntry<K, V>> ![Error<StorageError>]` | Value and version from the same read. |
| `contains(key: K)` | `bool ![Error<StorageError>]` | Same existence/failure semantics as get. |
| `page(cursor: Option<MemoryCursor>, page_size: u32)` | `MemoryPage<K, V> ![Error<StorageError>]` | `Memory::read<R>`; positive entry bound, None starts a scan. A changed snapshot invalidates the cursor rather than silently skipping/duplicating entries. |
| `keys()` | `List<K> ![Error<StorageError>]` | Bounded full scan under inherited storage limits; same snapshot rules as pages. Use page for large stores. |
| `prepare_put(key: K, value: V, condition: WriteCondition)` | `MemoryWriteIntent<K, V> ![Error<StorageError>]` | Validate encoding/target and bind a fresh operation identity; no backend mutation. Retain execution-context identity, not an assumed pure constant. |
| `prepare_delete(key: K, condition: WriteCondition)` | `MemoryWriteIntent<K, V> ![Error<StorageError>]` | Same preparation contract for deletion. |
| `intent.operation_ref()` | `StorageOperationRef ![]` | Observe the reference before submission so it can be retained for recovery. |
| `intent.commit()` | `WriteOutcome<MemoryWriteReceipt<K>, MemoryWriteRejection> ![Error<StorageError>]` | `Memory::write<R>`; atomically evaluate the condition and apply this one mutation. Reusing the same intent/reference reconciles/deduplicates, not a second write. |
| `store.reconcile(operation: StorageOperationRef)` | `ReconcileResult<MemoryWriteReceipt<K>, MemoryWriteRejection> ![Error<StorageError>]` | `Memory::read<R>`; query retained evidence without submitting the mutation again. |

| Convenience Mutation On `Store<K, V>` | Condition / Outcome |
|---|---|
| `put(key: K, value: V)` | Any. Create or replace. |
| `insert(key: K, value: V)` | Missing; existing key is a condition conflict. |
| `update(key: K, value: V)` | Exists; absent key is a condition conflict. |
| `put_versioned(key: K, value: V, version: MemoryVersion)` | Match the exact version. |
| `delete(key: K)` | Any; absent key is successful no-op. |
| `delete_versioned(key: K, version: MemoryVersion)` | Match the exact version; a mismatch is not successful deletion. |
| All rows above | Return `unit ![Error<StorageError>]`; prepare and commit once, preserving `Memory::write<R>` as requested metadata. Confirmed rejection becomes condition_conflict/rejected error; Unknown becomes outcome_unknown with its operation reference. |
| `clear()` | `unit ![Error<StorageError>]`; snapshot entries, then conditional per-key deletes. Records read and write actions; **not atomic**. Concurrent replacement causes a conflict instead of being silently deleted. Earlier deletes remain committed. |

| Storage Boundary | Required Rule |
|---|---|
| Identity across recompilation | Same deployment binding/stable region id/store path and compatible schema reach the same persistent data. A new source revision alone does not reset it. |
| Schema change | Reject incompatibility until an explicit migration runs; no automatic lossy coercion. |
| Atomicity | One prepared mutation and an explicitly submitted write batch each form one atomic commit. Separate commits and clear retain their own boundaries. |
| Idempotency | Same operation key with a different fingerprint is invalid. Deduplication is limited to the backend's retained evidence window. |
| Cancellation / timeout | If commitment may have occurred, preserve the operation ref and reconcile; cancellation is not rollback. Crash-recoverable operation mode must durably record the ref before dispatch and reject admission if that record cannot be saved. Volatile mode promises in-run reconciliation only, not recovery after process loss. |
| Durability | Receipt reports the achieved durability, never upgrades Volatile to Durable. |
| Query ordering | Backend-selected but stable for a valid scan snapshot; not Map insertion order. Unsupported snapshot retention returns a clear error, not fabricated consistency. |
| Cross-Store writes | `MemoryWriteBatch::new().add(first).add(next).commit()` submits a nonempty ordered set of prepared puts and deletes to one Memory backend. Members can use different Store types, regions and schemas. Each condition sees the effects of preceding members. A condition conflict or unchanged deletion rejects the batch and rolls back every member. |
| Batch authority | The explicit `Memory::commit_batch(operation, intents)` action can be handled as a unit. Its default requires the batch grant and ordinary write authority and policy admission for each member’s exact region and Store path before any mutation. |
| Batch identity and recovery | `MemoryWriteBatch::new()` allocates a batch key. `operation_ref()` fingerprints the ordered member identities using BLAKE3 over the UTF-8 prefix `etas.memory.batch.v1` followed by each fixed-width operation key and fingerprint. Retain the prepared batch or its operation reference before dispatch. Resubmitting it returns the original confirmed outcome within the retention window. Reusing its key with different members or order is rejected. |
| Batch evidence | Success returns `MemoryWriteReceipt<bytes>` with the batch operation reference and the first member’s target and revision. Reconcile the batch on that Store. Successful member receipts are also available through their existing references. Conflicts are retained at batch scope. Duplicate members and already submitted member intents cannot start a new batch. After an uncertain acknowledgement, reconcile or resubmit the same batch. |

For example, prepare an order and its audit record using their respective Store codecs, then submit both together.

```etas
let order = Orders.Items.prepare_put(id, value, WriteCondition::Missing);
let audit = History.Log.prepare_put(id, event, WriteCondition::Missing);
let batch = MemoryWriteBatch::new().add(order).add(audit);
let outcome = batch.commit();
```

### 15.3 Deferred Selections

`MemorySelection<V>` is a compiler-known deferred query value, not a pure
`Iter<V>`. It retains store identity, query encoding, limits and latent
requested/error summaries through captures, imports and prompt encoding.

| API | Result | Contract |
|---|---|---|
| `store.scan()` | `MemorySelection<V> ![]` | Describe a full scan without reading it yet. |
| `select(query: MemoryQuery<V>)` | `MemorySelection<V> ![Error<StorageError>]` | Validate an encoded query against the registered store language/version. Similarity queries require a matching adapter and index. Missing support yields `unsupported` without model calls. |
| `selection.take(count: usize)` | `MemorySelection<V> ![]` | At most count entries; zero selects none. Multiple entry bounds use the minimum. |
| `limit(bound: Limit)` | `MemorySelection<V> ![Error<StorageError>]` | Accept Tokens/ContextTokens as content budgets, not row counts. Other dimensions are invalid here; ordinary enclosing limits still apply. |
| `collect()` | `Array<V> ![Error<StorageError>]` | Execute bounded retrieval, recording `Memory::read<R>`. Each call is a new observation unless explicitly replayed; no hidden cross-call cache. |
| Prompt encoding of a selection | Inferred read/error summary | Materialize under the prompt's resolved measurement context. Missing tokenizer/measurement gives measure_unavailable; no implicit inference or summary generation. |

### 15.4 Session History And Context Publication

`std.agent.session` uses the storage outcomes above. [Message association](03-agents-tools-prompts-memory.md#31-message-as-the-agent-communication-value)
changes a value locally. Only explicit append requests a history write.

| Public Type | Shape / Contract |
|---|---|
| `SessionId` | Nominal string value; constructing it does not create/authorize a session. |
| `SessionCursor`, `SessionHistoryFence` | Backend-validated tokens tied to session, generation and selected history/context state. |
| `SessionContextContent` | Record `{ text: string, provenance: Map<string, string> }`; caller-produced derived content, not proof of correctness. |
| `SessionPublishedContext` | Record `{ content: SessionContextContent, fence: SessionHistoryFence, version: u64 }`. |
| `SessionSummary` | Record `{ text: string, message_count: usize }`; compatibility view of existing published content, never a summarizer request. |
| `SessionHistoryPage` | Record `{ fence: SessionHistoryFence, messages: Array<Message<JsonValue>>, published_context: Option<SessionPublishedContext>, summary: Option<SessionSummary>, cursor: Option<SessionCursor> }`. |
| `SessionContextReceipt` | Record `{ operation: StorageOperationRef, session: SessionId, generation: string, context_version: u64, durability: StorageDurability }`. |
| `SessionContextRejection` | Enum `StaleHistory`, `Rejected(StorageError)`. |
| `SessionLease` | Scoped, non-copyable exclusive session-routing token. Checked moves and backend generation validation prevent simultaneous owners; not an authority grant or ordinary SessionConfig record. |

| API | Result | Requested Action / Contract |
|---|---|---|
| `with_lease<R, effect E>(config: SessionConfig, body: SessionLease -> R ![E])` | `R ![E, Error<StorageError>]` | `Session::acquire`, `Session::release`; acquire one exclusive routing lease, run body, release on completion/unwind. Lease cannot escape; existing grants still required. |
| `handoff<R, effect E>(lease: SessionLease, next: SessionLease -> R ![E])` | `R ![E, Error<StorageError>]` | `Session::handoff`; consume the old generation, invoke next with its sole successor. May route that successor to an agent; no old-owner reuse. |
| `append(config: SessionConfig, message: Message<JsonValue>)` | `Message<JsonValue> ![Error<StorageError>]` | `Session::append(config, message)`. Append to an existing session and return the confirmed, bound message. |
| `config.reconcile_append(operation: StorageOperationRef)` | `ReconcileResult<Message<JsonValue>, StorageError> ![Error<StorageError>]` | `Session::reconcile_append(config, operation)`. Check the original session generation and operation without appending. |
| `history_page(config: SessionConfig, cursor: Option<SessionCursor>, page_size: u32)` | `SessionHistoryPage ![Error<StorageError>]` | `Session::read`; positive bounded page, no implicit session creation or model call. |
| `Conversation::load(config: SessionConfig)` | `Conversation ![Error<StorageError>]` | Load selected history/published context; preserve fence and cursor. Do not catch storage failure and silently abort or create an empty conversation. |
| `config.prepare_context(fence: SessionHistoryFence, content: SessionContextContent)` | `StorageOperationRef ![Error<StorageError>]` | Bind exact config/fence/content to an operation; no publication or generated summary. |
| `config.publish_context(fence: SessionHistoryFence, content: SessionContextContent, operation: StorageOperationRef)` | `WriteOutcome<SessionContextReceipt, SessionContextRejection> ![Error<StorageError>]` | `Session::publish`; atomic generation/history/context-version validation and publication, or confirmed/unknown outcome. |
| `config.reconcile_context(operation: StorageOperationRef)` | `ReconcileResult<SessionContextReceipt, SessionContextRejection> ![Error<StorageError>]` | `Session::reconcile`; resolve evidence without regenerating or republishing content. |

| Session Boundary | Rule |
|---|---|
| Lease failure | Confirmed transfer precedes successor invocation. Unwind releases or revokes the lease; uncertain backend outcomes fence use until reconciled or safely expired. Never assume release succeeded or repeat a handoff blindly. Failed transfer raises a non-resumable storage error. |
| Lease cleanup | On scope exit, including unwinding, a confirmed current generation is released through `Session::release(lease)`. The nearest matching explicit Handler takes precedence over the runtime default. If the last transfer has an uncertain outcome, the host revokes the chain using its scope credential and records the outcome. |
| Lease scope | Standard move/escape checking follows lease values through methods and containers. Ordinary session/message arguments remain copyable; passing them alone is not exclusive handoff. Lease ownership does not alter agent-instance ownership or authorize session reads/writes. |
| Effect coverage | `Session extends Memory`. Reads and both reconciliation operations require history-read authority. Append requires history-write and publication requires context-write. Session IDs are runtime payloads. |
| Append | Accept an unbound message or the same session ID. Reject other bindings before writing. Deduplicate atomically by session generation and message ID. The same bound message returns the stored result. Changed content or metadata raises `condition_conflict`. A new append advances the history fence. |
| Append uncertainty | Lost confirmation raises `outcome_unknown` with an operation reference bound to the generation, message ID and exact request. Call `reconcile_append`. A committed result returns the stored message. Only confirmed non-commit permits resubmission. Neither `Unresolved` nor `Expired` permits automatic retry. |
| Cursor / fence | A changed generation or incompatible history invalidates it; stale publication never overwrites newer context. |
| Retry | Reuse the exact operation and request. Changed content/fence requires a new prepared operation; unresolved/expired evidence is not a reason to blindly resend. |
| Retention | Publication does not delete history; retention/deletion remains separate. SummaryPlusRecent only selects existing published content. |
| Trust / limits | Provenance, nested secrecy, admission limits and cancellation remain checked; a public receipt record cannot manufacture backend confirmation. |


### 15.5 Storage Encoding And Query Contracts

These are standard data/spec APIs, not a universal serialization keyword.
Custom codecs are Etas values; they cannot grant resource access or export
protected values. A store view keeps its original resource identity.

| Public Contract | Definition / Rule |
|---|---|
| `StorageData` | Compiler-recognized marker spec for finite, persistable data. Primitive values, tuples, ordinary records/enums and data collections qualify recursively. Nominal identity is retained. |
| Excluded data | Live handles, tasks, continuations, flows, handlers, Sources and host secret handles are not admitted by a custom codec. Secret payload export still requires its explicit protected contract. |
| Trust-labelled data | Standard codecs may persist admitted Trusted/Untrusted/Public/Sanitized values only with their labels and protected provenance intact. User-defined decoding cannot manufacture trusted provenance or discard nested secrecy. |
| `StorageKey ~ StorageData + Eq` | Stable key identity. Equal keys require identical canonical encoded bytes; distinct unequal keys must not collide in their encoding. Raw float keys lack Eq. |
| `StorageCodec<T>` | Record `{ format: string, version: u32, encode: T -> Result<bytes, StorageError> ![], decode: bytes -> Result<T, StorageError> ![] }`. Format is nonempty; version is positive. |
| Codec callbacks | Deterministic, non-suspending, no mutable-capture observations or requested actions, including default-handled actions. The compiler checks behavior; semantic round-trip laws remain the implementer's obligation. |
| `MemoryQuery<V>` | Transparent record `{ language: string, version: u32, payload: bytes }`. V names the expected stored value type, not evidence that the backend accepted the query. |

| `std.memory` API | Result | Contract |
|---|---|---|
| `codec<T ~ StorageData>()` | `StorageCodec<T> ![]` | Derive a value codec when structural representation is available; otherwise require an explicit codec. Missing derivation is a compile-time error, not a runtime abort. |
| `key_codec<K ~ StorageKey>()` | `StorageCodec<K> ![]` | Derive canonical key encoding consistent with Eq, including order-independent map/set keys. |
| `store.with_codecs(key: StorageCodec<K>, value: StorageCodec<V>)` | `Store<K, V> ![]` | Declarative view with checked callback evidence and the same persistent place; no connection, migration or authority change. It does not modify other views. |
| `query<Q ~ StorageData, V>(language: string, version: u32, value: Q, codec: StorageCodec<Q> = std.memory.codec<Q>())` | `MemoryQuery<V> ![Error<StorageError>]` | Validate nonempty language/positive version, encode the payload and raise encoding failure. No backend query executes here; V is inferred from the receiving store. |

| Encoding / Backend Boundary | Rule |
|---|---|
| Defaults | Store operations use key_codec for K and codec for V unless a view installs explicit ones. Declaration of a region is declarative; every executable store use must resolve its codec evidence. Imported summaries preserve that evidence. |
| Standard encoding | Versioned binary data, not JSON/f64 conversion. Preserve integer widths/ranges, float encodings, record/enum identity, field names and logical container order. Match fields independently of construction-expression order. The selected storage-format profile publishes byte layout/test vectors; backend-native serialization is not an interchangeable encoding. |
| Key canonicalization | Key encoding ignores construction order and map/set insertion order where equality ignores them. Stable nominal/schema identity participates in the encoding. No physical addresses or randomized hashes as keys. |
| Schema compatibility | Codec format/version, nominal schema and representation fingerprint are part of the persistent binding. A different view cannot reinterpret existing bytes without compatibility validation or explicit migration. |
| Round trip | Value codecs preserve representation, including float bits and sequence order. Key codecs preserve Eq identity and may normalize irrelevant map/set order. Invalid bytes return a typed storage error; size/depth validation precedes unbounded allocation. |
| Custom code | Ordinary data with private representation can publish a codec from its defining module. Supplying one bypasses neither StorageData restrictions nor validation of decoded values. |
| Query extension | A store adapter pairs an encoder for a query language and version with a matching backend decoder and executor. Register the pair in the deployment binding. Unknown languages or versions yield `unsupported` and wrong result schemas yield `schema_mismatch`. |
| Query safety | Validate payloads and parameterize database access. A language string or payload never grants raw SQL, network access, secret access or cross-region authority. Retrieval remains Memory::read on the original place. |
| Backend variation | Query languages/index features are explicitly adapter-specific; CRUD and canonical storage contracts remain portable. No implicit embedding/model request on an unsupported similarity query. |

## 16. Scope Boundaries

Only the listed contracts are standard. Specialized libraries and policies
use public APIs under the same checks as application code.

| Area | Outside this contract |
|---|---|
| Data | Graphs, tensors, caches, big integers, decimals, complex numbers, arbitrary-precision JSON and JSON Schema derivation. |
| Text and time | Other charsets, locale data, timezone databases and business calendars. |
| I/O | Server sockets, stream seek/shared duplex adapters, file watching/link metadata, complete HTTP upgrade/framing state, other pipe APIs, cross-run reconnection and detach. |
| Lifecycle | Secret rotation, complete browser event deadlines, general transaction callbacks, session creation/retention administration and public checkpoint/query/export durability APIs. |
| Synchronization | Locks, semaphores and atomics. |
| Applications | Agent orchestration strategies, vendor codecs, HTTP and database clients, vector search, email and browser automation. |

For migration, use `Store.put` for unconditional writes and `Store.select` for
encoded queries. Legacy `upsert` and `query` may remain deprecated aliases with
the same action and error contracts. Move `related_to` to a retrieval package
and round-robin scheduling of agents to an orchestration package.
