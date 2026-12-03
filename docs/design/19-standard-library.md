# Standard Library

API contracts follow the [five-layer model](01-overview.md#4-language-and-library-boundaries), not implementation status. The index links companion contracts.

**API Index**

Method rows omit self; owner generics are inferred, method generics explicit. Grouped names share contracts. Opaque types use private representations/controlled constructors; omitted layouts are not `type T;`.

| Area | Owning Module | API Reference |
|---|---|---|
| Text and Unicode | `std.text`, `std.text.unicode`, `std.char`, `std.codec.text` | [Section 1](#1-strings-and-text-apis) |
| Tasks and scheduling | `std.task`, `std.task.scheduler` | [Section 2](#2-task-and-scheduling-apis) |
| JSON | `std.json` | [Section 3](#3-json-values) |
| Active agents and lifecycle | `std.agent` | [Section 4.5](#45-active-agent-contracts) |
| Model steps and native tool dispatch | `std.agent`, `std.agent.conversation`, `std.tool` | [Section 4](#4-single-step-agent-interaction) |
| Numeric helpers | `std.math` | [Section 5](#5-numeric-helpers) |
| Agent groups | `std.agent.group` | [Section 6](#6-round-robin-groups) |
| Logical trace stages | `std.runtime.trace` | [Section 7](#7-virtual-trace-stages) |
| Sanitization and release | `std.security.declassify` | [Section 8](#8-sanitization-and-declassification) |
| Containers, equality, hashing and ordering | `std.collections` | [Section 9](#9-collections-and-key-contracts) |
| Iteration, random access and consumers | `std.collections` | [Section 10](#10-iteration-and-effectful-consumption) |
| Sequence algorithms | `std.collections` | [Section 11](#11-generic-sequence-algorithms) |
| Optional values and results | `std.option`, `std.result` | [Section 12](#12-option-and-result-apis) |
| Console I/O | `std.io` | [Console API table](03-agents-tools-prompts-memory.md#24-standard-io) |
| Current terminal and display columns | `std.terminal`, `std.text` | [Terminal sessions](#146-current-terminal-sessions), [display width](#114-display-columns) |
| TCP, TLS and byte streams | `std.net.tcp`, `std.tls`, `std.stream` | [Substrate API tables](06-effect-system-and-inference.md#11-minimal-standard-actions) |
| Files, wire HTTP, codecs, secrets and browser transport | `std.fs`, `std.http.codec`, `std.codec.text`, `std.secret`, `std.crypto`, `std.browser.protocol` | [Substrate API tables](06-effect-system-and-inference.md#11-minimal-standard-actions) |
| Prompt construction and encoding | `std.agent.prompt`, `std.agent.schema` | [Prompt values](03-agents-tools-prompts-memory.md#4-prompt-values) |
| Session history and context publication | `std.agent.session` | [Section 15.4](#154-session-history-and-context-publication) |
| Persistent stores | `std.memory` | [Section 15](#15-persistent-stores-and-session-publication) |
| Concurrent combinators | `std.task` | [Full signatures and boundary cases](16-concurrency.md#3-standard-combinators) |
| Checked code generation | `std.compiler` | [Compiler API table](18-reflection-and-checked-code-generation.md#61-standard-library-surface) |
| Commands, PTY sessions and sandbox profiles | `std.command`, `std.host.command`, `std.host.sandbox` | [PTY APIs](#145-managed-pty-sessions), [sandboxing](06-effect-system-and-inference.md#3-command-sandboxing) |
| Time and randomness | `std.runtime.time`, `std.random` | [Section 13](#13-time-and-randomness) |
| Resource ownership and cleanup | `std.resource`, stream/transport/filesystem APIs | [Section 14](#14-managed-resource-lifecycles) |
| Incremental builders | `std.text.TextBuilder`, `std.bytes.BytesBuilder` | [Section 1.13](#113-incremental-text-and-byte-builders) |
| Bit sets and bounded deques | `std.collections` | [Section 9.9](#99-bit-sets), [section 9.10](#910-bounded-deques) |
| Grouping, counting and Top-K | `std.collections` | [Section 11.2](#112-grouping-counting-and-selection) |
| Effectful pull sources | `std.stream` | [Section 14.4](#144-effectful-pull-sources) |
| Storage/query encoding | `std.memory` | [Section 15.5](#155-storage-encoding-and-query-contracts) |

An index entry is not evidence of API completeness. [Section 16](#16-scope-boundaries)
lists capabilities not implied by these APIs.

## 1. Strings And Text APIs

### 1.1 Modules And Value Semantics

| Module | Responsibility |
|---|---|
| `std.text` | String queries, traversal, search, splitting, slicing, conversion, editing, and assembly |
| `std.text.unicode` | Grapheme segmentation, normalization, and Unicode case folding |
| `std.char` | Unicode scalar properties and scalar/integer conversion |
| `std.codec.text` | Encoding and decoding between text and bytes |

Strings are immutable UTF-8 values; char is a scalar, not a byte/grapheme. Updates preserve existing values; storage sharing is permitted, eager copying unnecessary. No new keywords, implicit mutable receivers or authority actions. Unless an error row is shown, these APIs have empty escaping rows and no external I/O; ordinary source effect inference is unchanged.

### 1.2 Positions And Ranges

| Position / Range | Contract |
|---|---|
| `len`, search results, `char_indices`, `grapheme_indices` | UTF-8 byte positions, including the positions paired with scalars/graphemes. |
| `char_get`, `char_slice` / `grapheme_slice` | Scalar ordinals / grapheme ordinals, not byte offsets. |
| Input index | `I ~ Index`; negative or unrepresentable positions are invalid. No implicit numeric conversion. |
| `Range<I>` | Normalize `[i, j)` to `i..j` and `(i, j]` to `(i + 1)..(j + 1)` with checked arithmetic. Ordered, in-bounds empty intervals are valid. |
| Byte slice | Both normalized endpoints must be UTF-8 scalar boundaries. Never clamp, round or reverse an invalid interval. |
| Invalid input | Optional accessor: `None`; checked accessor: `Error<TextError>`. |
| Source syntax | Generic `s[i]` and direct range slicing on `string` are not defined; select the coordinate-specific API. |

Use the existing [indexing rules](02-general-programming-constructs.md#21-numeric-conversion-and-indexing). For U+00E9, byte boundaries are 0/2, scalar interval [0, 1); byte position 1 cannot delimit a slice.

### 1.3 Length And Traversal

Unqualified API names belong to the table's module; grouped names share the signature.

| `std.text` API | Return Type | Behavior |
|---|---|---|
| `len(s: string)` | `usize` | UTF-8 byte length; constant-time |
| `char_count(s: string)` | `usize` | Number of Unicode scalars; scans the string |
| `is_empty(s: string)` | `bool` | Whether byte length is zero; constant-time |
| `is_ascii(s: string)` | `bool` | Whether all scalars are ASCII; true for an empty string |
| `chars(s: string)` | `Iter<char>` | Scalars in source order |
| `char_indices(s: string)` | `Iter<(usize, char)>` | Each scalar paired with its starting byte position |
| `lines(s: string)` | `Iter<string>` | Lines split at LF or CRLF, without the line terminator |

Text iterators are finite lazy std Iter values: retain source as needed, never eagerly materialize arrays or share mutable cursors. for uses the standard iteration contract, not new syntax/continuations. lines preserves internal empty lines but omits empty input/trailing terminator entries; bare CR is content. split differs below.

### 1.4 Search And Matching

| `std.text` API | Return Type | Behavior |
|---|---|---|
| `contains(s: string, pattern: string)` | `bool` | Whether an exact match exists |
| `starts_with(s: string, pattern: string)` | `bool` | Exact prefix test |
| `ends_with(s: string, pattern: string)` | `bool` | Exact suffix test |
| `find(s: string, pattern: string)` | `Option<usize>` | Starting byte position of the first match |
| `rfind(s: string, pattern: string)` | `Option<usize>` | Starting byte position of the last match |
| `find_from<I ~ Index>(s: string, pattern: string, start: I)` | `Option<usize> ![Error<TextError>]` | First match at or after `start`; validates the starting byte boundary |
| `find_all(s: string, pattern: string)` | `Iter<(usize, usize)>` | Non-overlapping half-open byte intervals, in ascending order |
| `count(s: string, pattern: string)` | `usize` | Number of matches using the `find_all` rule |

Matching is exact/case-sensitive, without normalization, folding, regex or locale. find_from returns original-string offsets; valid misses return None. Empty patterns match each scalar boundary once, including 0/len: find returns 0, rfind len, find_all advances to successive boundaries (one match on empty input). Splitting/replacement use the same rule.

### 1.5 Splitting

| `std.text` API | Return Type | Behavior |
|---|---|---|
| `split(s: string, separator: string)` | `Array<string>` | Eager exact splitting; preserves empty segments |
| `split_iter(s: string, separator: string)` | `Iter<string>` | Lazy form of the same operation |
| `split_once(s: string, separator: string)` | `Option<(string, string)>` | Split around the first match; excludes the separator |
| `rsplit_once(s: string, separator: string)` | `Option<(string, string)>` | Split around the last match; excludes the separator |
| `splitn(s: string, separator: string, n: usize)` | `Array<string>` | At most `n` segments; the last contains the unsplit remainder |
| `split_whitespace(s: string)` | `Iter<string>` | Split at runs of Unicode White_Space; omits empty segments |

Exact split uses nonoverlapping matches and preserves all empty segments: split("", ",") = [""], split("ab", "") = ["", "a", "b", ""]. splitn with 0 returns []; with 1 returns [s]. Absent separators make once variants return None.

### 1.6 Access And Slicing

| `std.text` API | Return Type | Behavior |
|---|---|---|
| `char_get<I ~ Index>(s: string, index: I)` | `Option<char>` | Access by scalar ordinal; invalid index returns `None` |
| `byte_slice<I ~ Index>(s: string, range: Range<I>)` | `string ![Error<TextError>]` | Checked UTF-8 byte interval |
| `char_slice<I ~ Index>(s: string, range: Range<I>)` | `string ![Error<TextError>]` | Checked scalar interval |
| `get_byte_slice<I ~ Index>(s: string, range: Range<I>)` | `Option<string>` | Optional form of `byte_slice` |
| `get_char_slice<I ~ Index>(s: string, range: Range<I>)` | `Option<string>` | Optional form of `char_slice` |
| `is_char_boundary<I ~ Index>(s: string, index: I)` | `bool` | Whether a byte position is a scalar boundary; invalid positions return false |

Byte boundaries include 0/len; char_count is invalid for scalar access but valid for an empty scalar slice. Optional invalid slices return None, never clamp/round/replace.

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

Empty replacement intervals insert; empty replacements delete, without mutating input. replace("ab", "", "-") = "-a-b-"; empty concat/join and zero repeat return "". Repeating empty text need not iterate n times. Case conversion may change byte/scalar counts; padding counts scalars, not graphemes/columns. reverse_chars can split combining/emoji sequences; reverse_graphemes preserves clusters.

### 1.8 Parsing And Formatting

Each listed N has concrete parse_N/from_N flows (e.g. parse_i32), not generic-name syntax.

| `std.text` API Family | Return Type | Behavior |
|---|---|---|
| `parse_N(s: string)`, for `N = i8, i16, i32, i64, i128, isize, u8, u16, u32, u64, u128, usize, f32, f64` | `Result<N, TextError>` | Parse a complete locale-independent numeric string; invalid input and overflow are explicit values |
| `from_N(value: N)`, for the same numeric types | `string` | Locale-independent numeric representation |
| `parse_bool(s: string)` | `Result<bool, TextError>` | Accept exactly `"true"` or `"false"` |
| `from_bool(value: bool)` | `string` | Produce `"true"` or `"false"` |
| `from_char(value: char)` | `string` | String containing exactly that scalar |
| `format(template: string, args: Array<string>)` | `Result<string, TextError>` | Positional substitution using already-rendered string arguments |

Parsing consumes the entire untrimmed locale-independent string. Integers use decimal/optional sign (unsigned rejects minus); floats add fractions/exponents. Toolchain-stable rendering round-trips finite floats; no ToString spec. format supports repeatable zero-based {0} placeholders and escaped {{/}}. Invalid braces/syntax/missing indices return Err(InvalidFormat); unused args allowed. No expression evaluation, reflection, implicit callbacks or interpolation syntax.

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

Normalization is NFC/NFD/NFKC/NFKD. Use [UAX #29](https://www.unicode.org/reports/tr29/) extended clusters and [UAX #15](https://www.unicode.org/reports/tr15/) normalization; pin data/algorithms in release compatibility metadata, not host locale. Equality/matching remain exact UTF-8 unless explicitly normalized/folded. Transformed offsets refer to transformed text.

### 1.10 Character Properties And Encoding

| Module | API | Return Type / Behavior |
|---|---|---|
| `std.char` | `c.is_whitespace()` | `bool`; Unicode White_Space property |
| `std.char` | `c.is_alphabetic()` | `bool`; Unicode Alphabetic property |
| `std.char` | `c.is_alphanumeric()` | `bool`; Alphabetic or Unicode number category |
| `std.char` | `c.is_control()` | `bool`; Unicode General_Category Cc |
| `std.char` | `c.is_ascii_digit()` | `bool`; ASCII `0` through `9` only |
| `std.char` | `c.to_u32()` | `u32`; scalar numeric value |
| `std.char` | `char.from_u32(value)` | `Option<char>`; reject surrogates and values beyond U+10FFFF |
| `std.codec.text` | `utf8_encode(s: string)` | `bytes`; UTF-8 encoding with no external action |
| `std.codec.text` | `utf8_decode(body: bytes, malformed: MalformedInput)` | `Result<string, TextCodecError>`; explicit rejection or U+FFFD replacement for malformed input |

Character properties share pinned Unicode data. Reuse [pure codec contracts](06-effect-system-and-inference.md#11-minimal-standard-actions), not new I/O effects; lossy decoding is explicit and can never produce invalid strings.

### 1.11 Errors And Performance

`TextError` is an ordinary standard-library ADT exported by `std.text`:

```etas
public enum TextError {
    InvalidIndex,
    InvalidRange,
    NotCharBoundary,
    ParseFailure,
    NumericOverflow,
    LengthOverflow,
    InvalidFormat,
}
```

| Condition | Outcome |
|---|---|
| Invalid access | InvalidIndex/InvalidRange; in-bounds byte endpoints inside scalars use NotCharBoundary. |
| Invalid numeric / format input | ParseFailure/NumericOverflow or InvalidFormat. |
| Repeat length overflow | LengthOverflow. |
| Failed search / optional access | `None`, not an error action. |
| Checked access | `Error<TextError>`; postfix `?` captures it into `Result`. |
| Parsing / formatting | Already returns `Result`; `?` does not unwrap it. |
| Allocation / resources | Execution faults/limits, not default recoverable TextError; no length wrap/truncated success. |

```etas
let piece: Result<string, TextError> = std.text.byte_slice("Etas", [1, 3))?;
let number: Result<i32, TextError> = std.text.parse_i32("42");
```

| Operation | Performance Contract |
|---|---|
| Byte length / emptiness | `O(1)`. |
| Scalar/grapheme count or ordinal lookup | May scan input; no cached index is required. Repeated `char_get` can be quadratic. |
| Sequential scalar traversal | Linear in input bytes. |
| `concat`, `join` | Linear in part count plus output bytes; checked bulk assembly, not repeated prefix copying. |
| Lazy text iterators | No complete result array; producing individual segments may allocate. |
| Slices / trims / split segments | Sharing is permitted, not guaranteed. A small retained result may keep the source backing alive. |

Incremental builders use the existing restricted `var self` rule in section
1.13. This chapter adds no receiver-update operator, regular-expression syntax
or general interpolation syntax.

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

`std.text.TextBuilder` and `std.bytes.BytesBuilder` are ordinary opaque
value types, not shared mutable buffers. The table shows updating receivers
explicitly; they require a direct local `var` and cannot suspend.

| Owner / API | Result | Contract |
|---|---|---|
| `TextBuilder.new()` / `BytesBuilder.new()` | Respective builder `![]` | Empty value; no host action. |
| `TextBuilder.append(var self, part: string)` | `unit ![]` | Append exact UTF-8 text; no normalization or implicit formatting. |
| `TextBuilder.append_char(var self, value: char)` | `unit ![]` | Append the scalar's UTF-8 encoding. |
| `BytesBuilder.append(var self, part: bytes)` | `unit ![]` | Append exact bytes. |
| `BytesBuilder.push(var self, value: u8)` | `unit ![]` | Append one byte. |
| Each builder's `len_bytes()`, `is_empty()` | `usize`, `bool`, both `![]` | Constant-time logical observations. |
| Each builder's `clear(var self)` | `unit ![]` | Clear this binding; previously copied builders/results are unchanged. |
| `TextBuilder.build()` / `BytesBuilder.build()` | `string ![]` / `bytes ![]` | Materialize an immutable value without consuming or clearing the builder. |

| Builder Boundary | Rule |
|---|---|
| Snapshot / failure | Copying preserves a value snapshot. Updates use normal commit-on-return semantics; unwind does not expose a partial receiver update. |
| Cost | A linear append history has total work O(part count + appended bytes), excluding final builds and retained snapshots. No repeated copying of the entire prefix. |
| Retained versions | Chunk sharing/COW is allowed; retained snapshots account for their own storage. Repeated build may copy the full output each time. |
| Limits | Check length arithmetic before commit; allocation faults and inherited execution-limit handling apply. No silent truncation or byte-to-text conversion. |

```etas
var output = std.text.TextBuilder.new();
output.append("Result: ");
output.append("accepted");
let text = output.build();
```

### 1.14 Display Columns

These `std.text` algorithms measure single-line plain text using section 1.9's pinned Unicode data, not ANSI/font/terminal state. All have `![]` and return Result errors, not Error actions.

| `std.text` Type | Contract |
|---|---|
| `ColumnWidth` / `ColumnBias` | Enums `One, Two` / `Before, After`. |
| `WidthPolicy` | Record `{ ambiguous: ColumnWidth, emoji: ColumnWidth }`; `DefaultWidthPolicy` uses One/Two; release-pinned cluster-width rules. |
| `DisplayError` | Enum `ControlCharacter`, `InvalidColumns`, `InvalidTabWidth`, `LengthOverflow`. |

| Full API | Result | Contract |
|---|---|---|
| `std.text.display_width(text: string, policy: WidthPolicy = DefaultWidthPolicy)` | `Result<usize, DisplayError>` | Whole clusters: wide Chinese characters use two columns, combining sequences retain base width, emoji sequences use policy, not component sums. |
| `std.text.truncate_columns(text: string, max_columns: usize, policy: WidthPolicy = DefaultWidthPolicy)` | `Result<string, DisplayError>` | Longest complete-grapheme prefix within the column bound; no ellipsis or padding. |
| `std.text.slice_columns(text: string, start: usize, end: usize, policy: WidthPolicy = DefaultWidthPolicy)` | `Result<string, DisplayError>` | Require `0 <= start <= end <= width`; retain whole clusters within [start, end), excluding partial boundary clusters; no padding. |
| `std.text.column_to_byte(text: string, column: usize, bias: ColumnBias, policy: WidthPolicy = DefaultWidthPolicy)` | `Result<usize, DisplayError>` | Require 0..width inclusive; Before/After chooses preceding/following cluster boundary, earliest/latest on zero-width ties. |
| `std.text.expand_tabs(text: string, tab_width: usize, start_column: usize = 0, policy: WidthPolicy = DefaultWidthPolicy)` | `Result<string, DisplayError>` | Positive tab width; replace tabs with spaces to the next absolute tab stop, measuring other clusters with policy. |

Reject Cc controls and line/paragraph separators; only expand_tabs accepts Tab. No normalization; checked column/length arithmetic; linear traversal in input/output bytes. Measurement, clipping and hit-testing share one policy. Rendering may differ: [UAX #11](https://www.unicode.org/reports/tr11/) is not a universal terminal-width specification. EDK owns multiline layout, styling and control escaping.

## 2. Task And Scheduling APIs

Scope, cancellation and continuation rules: [Concurrency](16-concurrency.md#111-handler-based-scheduling).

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
| `std.task.await<T, effect E>(task: Task<T, E>)` | `T` | Perform Async.await; deliver result/failure without blocking the scheduler thread. |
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
        Async.yield() as k => {
            scope.requeue(k, ());
        }

        Async.await(job) as k => {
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

std.json owns the shared transparent recursive JSON ADT and pure codecs; EDK reuses it rather than defining incompatible HTTP/model payload trees:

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

Payload Array/Map refer to std containers, not JSON variants. Values are directly constructible/matchable and immutable; arrays are ordered, string-keyed objects unordered. Duplicate keys keep the last value; spelling/whitespace/duplicates are not preserved.

| API | Return Type | Contract |
|---|---|---|
| `std.json.parse(text: string)` | `Result<JsonValue, JsonError>` | Parse one complete JSON value, allowing surrounding JSON whitespace but no trailing non-whitespace content. Reject malformed input and numbers outside the supported finite numeric range. |
| `std.json.stringify(value: JsonValue)` | `Result<string, JsonError>` | Encode JSON without performing I/O. Reject non-finite numeric values. Object output order is not a canonical-signing contract. |

Both APIs have ![] and explicit Err values, not Error actions or special ? handling. Number(f64) covers JSON's number category, not exact decimals/large integers; parsing may round and numeric spelling is lost.

## 4. Single-Step Agent Interaction

### 4.1 Purpose And Ownership

`Agentic.step<C, O>` performs one generation without executing tools, retrying or repairing output. The full `Agentic.infer<C, O>` controller combines step, checked tool invocation and conversation assembly.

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
| `AssistantTurn` | Protocol turn, not Message<T> provenance. Requests exist only in StepDecision.CallTools. |
| `provider_data` | Public continuation data, not host-only objects; cannot override profile/tools/policy/budget. |
| Content | Text/JSON does not imply complete multimodal support. |
| Final / CallTools | Produced Final passes Schema<O>; CallTools contains nonempty unexecuted requests, never a simultaneous final answer. Reject empty batches/invalid transitions. Caller records prove no model execution. |
| Invalid output | Stopped, without hidden repair. |
| `StepDiagnostic` | Stable code, diagnostic message, optional schema/argument path; do not branch on messages. |
| Usage | Unknown is not zero; preserve cost and conservatively enforce parent limits. Caller-built usage is not execution evidence. |

### 4.3 Public APIs

Results are not implicit ![] bounds; section 4.4 preserves inferred errors/behavior.

| API | Return Type | Contract |
|---|---|---|
| `perform infer<O>(prompt: Prompt)` | `O` | Agent-method API; compiler supplies checked identity and schema. |
| `perform infer<O>(data: T, system: Trusted<string>)` | `O` | Infer `T ~ PromptEncode`; build system/data channels and request the same action. Both overloads infer O when omitted; see [inference rules](06-effect-system-and-inference.md#12-agentic-runtime-actions). |
| `std.agent.step<C, O>(conversation: Conversation, schema: Schema<O>)` | `StepResult<C, O>` | One Agentic.step in current context with this output schema; no tools/repair calls. |
| `std.tool.reference(tool)` | `ToolRef` | Pure description of resolved Etas/imported native tool and revision; no flow/raw-name substitute. |
| `std.tool.invoke<C>(call: ToolCall<C>)` | `ToolResult<C>` | Resolve/check tool, dispatch Etas body/declared primitive, validate/encode result and correlate call_id. |
| `std.agent.conversation.from_prompt(prompt: Prompt)` | `Conversation` | Pure in-memory construction preserving channels/trust; no persistent-history I/O. |
| `std.agent.conversation.append_step<C, O>(conversation: Conversation, step: StepResult<C, O>)` | `Result<Conversation, StepDiagnostic>` | Pure new conversation with full turn/requests/provider metadata; validate transition, execute nothing. |
| `std.agent.conversation.append_results<C>(conversation: Conversation, results: Array<ToolResult<C>>)` | `Result<Conversation, StepDiagnostic>` | Pure new conversation with one result per pending call; reject missing/duplicate/foreign ids or invalid order. Not proof of tool execution. |

Infer O from schema/expected type; C comes from the active method or handled inference request, including handlers defined in ordinary flows. Naming C or constructing protocol data cannot obtain its identity/tools/context.

Before provider access validate the next conversation state, including pending results. History/metadata are data, not trust, approval or usage evidence. Append CallTools before results; correlate ids and assemble the entire pending set once in provider-required order, irrespective of supplied array order. Final/Stopped have no result slots. Mock ToolResults are caller feedback, never execution evidence.

### 4.4 Effects, Execution Checks, And Failures

Default step handling retains requested/default Agentic.step facts and NonDeterministic behavior. Inherit model/tool configuration, trace specs, policy, limits, cancellation and replay; conversation/schema/records grant none of these.

Checked invocation proceeds in this order:

| Phase | Contract |
|---|---|
| Admission | Before providers, check C's tool/revision/authority/trace/cancellation; reject stale/forbidden/out-of-surface calls. |
| Model arguments | Decode declared visible schema, not caller claims; reject injected keys. |
| Binding | Caller handlers plus invocation restrictions/budgets; fill defaults/injections in declaration order. Provider/handler behavior counts against tool boundary, without hidden privilege. |
| Validation | Effective types, exact authority/approval, sandbox/limits, then receiver access. Injected identities are data, not proof. |
| Execution | After binding/validation, dispatch and validate/encode output. Separate provider actions from tool execution. |

Source calls may override injection under normal rules; model invoke cannot. Non-schema providers retain scope/capture/secret checks. Binding failures prevent body entry without provider rollback. Boundary diagnostics may become Err(StepDiagnostic), not a blanket catch of provider/body Error<E>. Stopped is a model outcome, not transport/cancellation/budget/policy failure. ? captures one Error family; ToolResult.result is already a Result.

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
| `A { fields }` | `Agentic.create<A>`; complete supplied/defaulted/injected fields before Autonomous startup. No implicit child defaults. Fresh children belong here; existing references do not. |
| `a.method(args)` | Same-task checked invocation, recorded as default-handled `Agentic.call<A.method>`; no mailbox, implicit future or conflicting-call queue. |
| `std.task.start/await` | Explicit task concurrency and completion; preserve instance-access summaries. |
| Member tool dispatch | Bind an immutable state copy at the model/step boundary, not live receiver access. Calls through stored agent references still require access checks. |

[`@inject`](02-general-programming-constructs.md#72-scoped-injection) uses prelude
`Inject<T>.get(name: string) -> T` or an explicit action. Fields resolve at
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


## 6. Round-Robin Groups

### 6.1 Public Contract

`std.agent.group.round_robin` repeatedly invokes a homogeneous array of
state-transforming callbacks in array order. The state can contain an
application conversation or transcript. Agents with different entry signatures
are adapted with ordinary closures to this shared state contract.

```etas
module std.agent.group;

public enum GroupError { EmptyParticipants, }
public enum GroupStop { PredicateSatisfied, TurnLimitReached, }
public type RoundRobinResult<S> = {
    public state: S,
    public turns: usize,
    public reason: GroupStop,
};
```

| `std.agent.group` API | Return Type | Contract |
|---|---|---|
| `round_robin<S, effect E>(participants: Array<(S) -> S ![E]>, initial: S, max_turns: usize, stop_when: (S) -> bool ![])` | `RoundRobinResult<S> ![E, Error<GroupError>]` | Sequential state-transforming callbacks; reject an empty roster and preserve callback effects and inherited constraints. |

| Boundary | Required Step |
|---|---|
| Entry | Reject an empty roster with `Error<GroupError>.raise(EmptyParticipants)`. |
| Initial state | Set `state = initial`, `turns = 0`; test `stop_when` once. Success returns `PredicateSatisfied` with zero turns. |
| Each allowed turn | Call index `turns % participants.len()`; after success replace state and increment turns once. |
| After each turn | Test `stop_when`; success wins even on the final allowed turn. |
| Exhausted turn allowance | Return state and `TurnLimitReached`. With a nonempty roster and zero allowance, return the initial state unless the initial predicate succeeded. |
| Counting | One turn is one callback, across all participants; three participants and five turns invoke `0, 1, 2, 0, 1`. Every call starts at zero. |

### 6.2 Effects, Failure And Ownership

Calls are sequential. The next participant observes the state returned by its
predecessor. `E` joins callback escaping rows; requested actions and capture
dependencies propagate separately, including Agentic actions when inference
is reachable. `stop_when` must be deterministic, non-suspending, independent of
mutable captures and free of requested actions; `![]` alone is insufficient.
It is evaluated once at each specified boundary.

The combinator inherits handlers, policies, budgets, cancellation, trace and
session context. `max_turns` is an algorithm bound. Inherited execution limits
can terminate the call earlier and keep their existing failure behavior.
Callback errors and execution faults propagate immediately. Completed external
actions retain their effects. The combinator performs no implicit retries or
state rollback. Its implementation is an ordinary checked Etas loop.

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
| `declassify<T, U>(value: Secret<T>, strategy: DeclassificationStrategy<T, U>, reason: string)` | `Sanitized<U> ![Error<SecurityError>]` | Standard handling consumes `Secret.declassify`; retain it in requested/default metadata, authorize release and preserve provenance. |

| Strategy / Value | Contract |
|---|---|
| Strategy handle | Immutable opaque reference issued through a trusted binding; carries implementation, revision and exact input/output types. |
| Strategy body | May be checked Etas `T -> Result<U, SecurityError> ![]`; binding evidence associates it with the protected contract. |
| Selection | Explicit argument on every call. Application/EDK helpers such as `sanitize.html` must define and select their own strategy. |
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

The operation requests a new checked action `Secret.declassify` on the existing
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
`Secret.declassify`, not a fabricated escaping `Secret` tag. A raw perform with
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
| `Hasher.new(seed: u64 = 0)` | `Hasher ![]` | Create an empty deterministic non-cryptographic state. The default constructor performs no implicit entropy or host action. |
| `Hasher.write(data: bytes)` | `Hasher ![]` | Return a state extended by these bytes, preserving the input state. Processing is linear in input bytes. |
| `Hasher.finish()` | `u64 ![]` | Observe the current digest without changing the state. Hash values are not a persistent encoding, signature, or cryptographic digest. |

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
| `Array<T>.new()` | `Array<T>` | Empty array; `O(1)`. |
| `Array<T>.from_iter(items: Iter<T>)` | `Array<T>` | Bulk construction; `O(n)` excluding iterator work. |
| `Array<T>.init<effect E>(count: usize, f: usize -> T ![E])` | `Array<T> ![E]` | Call f once per index from 0 to count-1 in order; O(count) plus callback work. Zero calls none. Failure stops later callbacks; no partial array returned. |
| `Array<T>.repeat(count: usize, value: T)` | `Array<T>` | Value copies in every position; O(count). T must permit repetition; this cannot clone an affine handle or introduce a shared mutable object. |
| `Array<T>.split_at<I ~ Index>(index: I)` | `(Slice<T>, Slice<T>) ![Error<IndexError>]` | Views before/from index; 0 and len are valid; O(1) construction. |
| `Array<T>.retain<effect E>(predicate: T -> bool ![E])` | `Array<T> ![E]` | Return a filtered value, not receiver mutation; input-order callbacks once per item, O(n) plus callback work. |
| `Array<T>.len()`, `is_empty()` | `usize`, `bool` respectively | `O(1)`. |
| `Array<T>.get<I ~ Index>(index: I)` | `Option<T>` | Optional access; `O(1)`. |
| `Array<T>.at<I ~ Index>(index: I)` | `T ![Error<IndexError>]` | Checked access; `O(1)`. |
| `Array<T>.first()`, `last()` | `Option<T>` | First/last element; `None` on empty; `O(1)`. |
| `Array<T>.push(value: T)` | `Array<T>` | Append; amortized `O(1)` with reusable backing. |
| `Array<T>.pop()` | `(Array<T>, Option<T>)` | Remove the last element; `O(1)` with reusable backing. Empty returns an empty array and `None`; do not rebuild the prefix by traversal. |
| `Array<T>.extend(values: Array<T>)` | `Array<T>` | Append in argument order; amortized `O(m)` with reusable backing. |
| `Array<T>.set<I ~ Index>(index: I, value: T)` | `Array<T> ![Error<IndexError>]` | Replace an existing element; `O(1)` with reusable backing. |
| `Array<T>.insert<I ~ Index>(index: I, value: T)` | `Array<T> ![Error<IndexError>]` | Insert before the index; `len()` is allowed; `O(n)`. |
| `Array<T>.remove<I ~ Index>(index: I)` | `(Array<T>, T) ![Error<IndexError>]` | Remove an existing index and return its old value; `O(n)`. |
| `Array<T>.reverse()` | `Array<T>` | Reversed value; `O(n)`. |
| `Array<T>.clear()` | `Array<T>` | Empty value; old snapshots remain valid. |
| `Array<T>.iter()` | `Iter<T>` | Lazy element-order snapshot; `O(1)` construction. |
| `List<T>.new()`, `from_iter(items: Iter<T>)` | `List<T>` | Empty / ordered bulk construction; `O(1)` / `O(n)`. |
| `List<T>.len()`, `is_empty()` | `usize`, `bool` respectively | `len` is `O(n)`; emptiness is `O(1)`. |
| `List<T>.head()`, `tail()` | `Option<T>`, `Option<List<T>>` respectively | `None` on empty; otherwise observe head/tail; `O(1)`. |
| `List<T>.get<I ~ Index>(index: I)` | `Option<T>` | Traverse to the requested position; `O(n)` worst case. |
| `List<T>.at<I ~ Index>(index: I)` | `T ![Error<IndexError>]` | Checked positional access; `O(n)` worst case. |
| `List<T>.push(value: T)` | `List<T>` | Prepend, equivalent to `value :: self`; `O(1)`. |
| `List<T>.pop()` | `(List<T>, Option<T>)` | Return tail and head; empty returns itself and `None`; `O(1)`. |
| `List<T>.extend(prepended: List<T>)` | `List<T>` | Preserve the existing cons-oriented contract: `prepended` followed by `self`; `O(m)`, sharing the old tail. Unlike array `extend`, this prepends. |
| `List<T>.reverse()` | `List<T>` | Reversed list; `O(n)`. |
| `List<T>.clear()` | `List<T>` | Empty value; old snapshots remain valid. Releasing unshared nodes may take `O(n)`. |
| `List<T>.iter()` | `Iter<T>` | Lazy head-to-tail snapshot; `O(1)` construction. |
| `Slice<T>.len()`, `is_empty()` | `usize`, `bool` respectively | `O(1)`. |
| `Slice<T>.get<I ~ Index>(index: I)` | `Option<T>` | Index relative to the view; `O(1)`. |
| `Slice<T>.at<I ~ Index>(index: I)` | `T ![Error<IndexError>]` | Checked view-relative access; `O(1)`. |
| `Slice<T>.first()`, `last()` | `Option<T>` | First/last view element; `O(1)`. |
| `Slice<T>.to_array()` | `Array<T>` | Materialize this view, not its full source; `O(n)`. |
| `Slice<T>.iter()` | `Iter<T>` | Lazy view-order snapshot; `O(1)` construction. |

Array/slice views take O(1) to construct, retain their source and follow existing range boundaries. Rebinding the source cannot change a view; constructors cannot forge out-of-bounds views. Releasing unshared storage, including clear, may take linear time.

### 9.4 Maps And Sets

Map keys/set elements require `Hash ~ Eq`, including literals/generics; stored map values need no Hash. `new()` uses `Hasher.new()`; `with_hasher` starts each key hash from its independent stored base. Section 9.1 qualifies expected costs.

| Owner / API | Return Type | Behavior And Cost |
|---|---|---|
| `Map<K, V>.new()`, `with_hasher(base: Hasher)` | `Map<K, V>` | Empty map; `O(1)`. |
| `Map<K, V>.from_entries(items: Iter<(K, V)>)` | `Map<K, V>` | Bulk build in iterator order; duplicate keys keep the last value and first position; expected `O(n)`. |
| `Map<K, V>.len()`, `is_empty()` | `usize`, `bool` respectively | `O(1)`. |
| `Map<K, V>.get(key: K)` | `Option<V>` | Missing is `None`; expected `O(1)`. |
| `Map<K, V>.contains_key(key: K)` | `bool` | Membership; expected `O(1)`. |
| `Map<K, V>.insert(key: K, value: V)` | `Map<K, V>` | Insert/replace, retaining an existing key's position; expected amortized `O(1)` with reusable backing. |
| `Map<K, V>.remove(key: K)` | `Map<K, V>` | Remove if present; missing is unchanged; expected amortized `O(1)` with reusable backing. |
| `Map<K, V>.take(key: K)` | `(Map<K, V>, Option<V>)` | Remove and return the old value; same bounds as `remove`. |
| `Map<K, V>.update<effect E>(key: K, f: Option<V> -> Option<V> ![E])` | `Map<K, V> ![E]` | Call `f` once; `Some` inserts/replaces and `None` removes; no mutable entry reference escapes. |
| `Map<K, V>.merge<effect E>(other: Map<K, V>, resolve: (K, V, V) -> V ![E])` | `Map<K, V> ![E]` | Visit `other` in iteration order; resolve only conflicts using key/left/right values. Retain left positions and append new right keys; expected `O(n + m)` plus callbacks. |
| `Map<K, V>.iter()`, `keys()`, `values()` | `Iter<(K, V)>`, `Iter<K>`, `Iter<V>` respectively | Lazy insertion-order snapshots; traversal linear in live entries with amortized bounded tombstone work. |
| `Map<K, V>.clear()` | `Map<K, V>` | Empty map retaining its hashing policy. |
| `Set<T>.new()`, `with_hasher(base: Hasher)` | `Set<T>` | Empty set; `O(1)`. |
| `Set<T>.from_iter(items: Iter<T>)` | `Set<T>` | Keep first occurrences in input order; expected `O(n)`. |
| `Set<T>.from_list(items: List<T>)` | `Set<T>` | Compatibility convenience with the same semantics as `from_iter(items.iter())`. |
| `Set<T>.len()`, `is_empty()` | `usize`, `bool` respectively | `O(1)`. |
| `Set<T>.contains(value: T)` | `bool` | Membership; expected `O(1)`. |
| `Set<T>.insert(value: T)`, `remove(value: T)` | `Set<T>` | Existing insert/missing remove leaves the logical value unchanged; expected amortized `O(1)` with reusable backing. |
| `Set<T>.union(other: Set<T>)` | `Set<T>` | Left order, then previously absent right elements; expected `O(n + m)`. |
| `Set<T>.intersection(other: Set<T>)`, `difference(other: Set<T>)` | `Set<T>` | Retain qualifying left elements in left order; expected `O(n + m)`. |
| `Set<T>.symmetric_difference(other: Set<T>)` | `Set<T>` | Left-only elements, then right-only elements; expected `O(n + m)`. |
| `Set<T>.is_subset(other: Set<T>)`, `is_disjoint(other: Set<T>)` | `bool` | Membership tests with short circuiting; expected `O(n + m)`. |
| `Set<T>.iter()` | `Iter<T>` | Lazy insertion-order snapshot. |
| `Set<T>.clear()` | `Set<T>` | Empty set retaining its hashing policy. |

`Map.from_entries(List<(K, V)>)` delegates to the iterator overload. Rehash/removal/compaction preserve survivor order; equal-key replacement retains the stored representative. Failed callbacks return no updated container and do not undo completed external actions.

### 9.5 Stacks, Queues And Deques

| Owner / API | Return Type | Behavior And Cost |
|---|---|---|
| `Stack<T>.new()`, `Queue<T>.new()`, `Deque<T>.new()` | Respective container | Empty value; `O(1)`. |
| Each container's `from_iter(items: Iter<T>)` | Respective container | `O(n)` bulk build; iterator order is the subsequent pop order for stack/queue and front-to-back order for deque. |
| Each container's `len()`, `is_empty()` | `usize`, `bool` respectively | `O(1)`. |
| `Stack<T>.push(value: T)`, `Queue<T>.push(value: T)` | Respective container | Add to stack top / queue back; amortized `O(1)` with reusable backing. |
| `Stack<T>.pop()`, `Queue<T>.pop()` | `(Container<T>, Option<T>)` | Remove stack top / queue front; `None` on empty; amortized `O(1)`. `Container` here denotes the respective owner, not a new type. |
| `Stack<T>.peek()`, `Queue<T>.peek()` | `Option<T>` | Observe the next pop result without removing it; `O(1)`. |
| `Deque<T>.push_front(value: T)`, `push_back(value: T)` | `Deque<T>` | Add at the selected end; amortized `O(1)`. |
| `Deque<T>.pop_front()`, `pop_back()` | `(Deque<T>, Option<T>)` | Remove at the selected end; `None` on empty; amortized `O(1)`. |
| `Deque<T>.peek_front()`, `peek_back()` | `Option<T>` | Observe an end without removal; `O(1)`. |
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
| `OrderedMap<K, V>.new()`, `new(compare: (K, K) -> i32 ![])` | `OrderedMap<K, V>` | Empty map; `O(1)`. |
| `OrderedMap<K, V>.from_entries(items: Iter<(K, V)>)`, `from_entries(items: Iter<(K, V)>, compare: (K, K) -> i32 ![])` | `OrderedMap<K, V>` | Default/custom-order bulk build; last equivalent value wins while the first key representative is retained; `O(n log n)` comparisons or better. |
| `OrderedMap<K, V>.len()`, `is_empty()` | `usize`, `bool` respectively | `O(1)`. |
| `OrderedMap<K, V>.get(key: K)`, `contains_key(key: K)` | `Option<V>`, `bool` respectively | Ordered lookup; `O(log n)` comparisons. |
| `OrderedMap<K, V>.insert(key: K, value: V)`, `remove(key: K)` | `OrderedMap<K, V>` | Balanced update; `O(log n)` comparisons/path work. Missing removal preserves the value. |
| `OrderedMap<K, V>.take(key: K)` | `(OrderedMap<K, V>, Option<V>)` | Remove and return the old value; `O(log n)`. |
| `OrderedMap<K, V>.first()`, `last()` | `Option<(K, V)>` | Least/greatest entry; `O(log n)` or better. |
| `OrderedMap<K, V>.lower_bound(key: K)`, `upper_bound(key: K)` | `Option<(K, V)>` | First key greater than or equal to / strictly greater than the argument; `O(log n)`. |
| `OrderedMap<K, V>.iter()`, `keys()`, `values()` | `Iter<(K, V)>`, `Iter<K>`, `Iter<V>` respectively | Ascending key order; `O(n)` traversal and `O(log n)` cursor state. |
| `OrderedMap<K, V>.range(lower: Option<K>, upper: Option<K>, include_lower: bool = true, include_upper: bool = false)` | `Iter<(K, V)>` | Lazy bounded traversal; `None` is unbounded; `O(log n + k)` consumption. |
| `OrderedSet<T>.new()`, `new(compare: (T, T) -> i32 ![])` | `OrderedSet<T>` | Empty set; `O(1)`. |
| `OrderedSet<T>.from_iter(items: Iter<T>)`, `from_iter(items: Iter<T>, compare: (T, T) -> i32 ![])` | `OrderedSet<T>` | Default/custom-order bulk build; retain the first equivalent representative; `O(n log n)` comparisons or better. |
| `OrderedSet<T>.len()`, `is_empty()` | `usize`, `bool` respectively | `O(1)`. |
| `OrderedSet<T>.contains(value: T)` | `bool` | `O(log n)`. |
| `OrderedSet<T>.insert(value: T)`, `remove(value: T)` | `OrderedSet<T>` | Balanced update; `O(log n)`. |
| `OrderedSet<T>.first()`, `last()`, `lower_bound(value: T)`, `upper_bound(value: T)` | `Option<T>` | Corresponding ordered-map rule; `O(log n)` or better. |
| `OrderedSet<T>.iter()` | `Iter<T>` | Ascending order; `O(n)` traversal. |
| `OrderedSet<T>.range(lower: Option<T>, upper: Option<T>, include_lower: bool = true, include_upper: bool = false)` | `Iter<T>` | The same bound rules and `O(log n + k)` consumption. |
| `OrderedSet<T>.union(other: OrderedSet<T>)`, `intersection(other: OrderedSet<T>)`, `difference(other: OrderedSet<T>)`, `symmetric_difference(other: OrderedSet<T>)` | `OrderedSet<T> ![Error<CollectionError>]` | Ascending merge, O(n + m) comparisons/output work; equivalent representatives prefer the left input. |
| `OrderedSet<T>.is_subset(other: OrderedSet<T>)`, `is_disjoint(other: OrderedSet<T>)` | `bool ![Error<CollectionError>]` | Short-circuit ordered merge; O(n + m) comparisons or better. |
| `OrderedMap<K, V>.split_at_key(key: K)` | `(OrderedMap<K, V>, OrderedMap<K, V>)` | Keys below / at-or-above key; same comparator; O(log n) tree-path work with sharing. |
| `OrderedSet<T>.split_at_value(value: T)` | `(OrderedSet<T>, OrderedSet<T>)` | Same split rule for values. |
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
| `new()`, `new(compare: (P, P) -> i32 ![])` | `PriorityQueue<T, P>` | Empty queue; `O(1)`. |
| `from_entries(items: Iter<(P, T)>)`, `from_entries(items: Iter<(P, T)>, compare: (P, P) -> i32 ![])` | `PriorityQueue<T, P>` | Default/custom-order bulk heap construction; `O(n)` comparisons. Input order breaks ties. |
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

`bytes` is the existing immutable byte-sequence type, not a new collection
keyword. These free flows belong to `std.bytes`; existing receiver `len`,
`get`, `at`, checked slicing and `iter` conveniences follow the same rules.
All rows have `![]` unless a checked error is shown. Text encoding/decoding
remains in `std.codec.text` as specified in section 1.10; byte operations do not
silently decode text or normalize request bodies.

| `std.bytes` API | Return Type | Behavior And Cost |
|---|---|---|
| `empty()` | `bytes` | Empty sequence; `O(1)`. |
| `from_array(values: Array<u8>)` | `bytes` | Preserve every byte in order; `O(n)` or backing reuse. |
| `to_array(value: bytes)` | `Array<u8>` | Value-preserving conversion; `O(n)` or backing reuse. |
| `len(value: bytes)`, `is_empty(value: bytes)` | `usize`, `bool` respectively | `O(1)`. |
| `get<I ~ Index>(value: bytes, index: I)` | `Option<u8>` | `None` for an invalid index; `O(1)`. |
| `at<I ~ Index>(value: bytes, index: I)` | `u8 ![Error<IndexError>]` | Checked access; `O(1)`. |
| `slice<I ~ Index>(value: bytes, range: Range<I>)` | `bytes ![Error<IndexError>]` | The established checked range rules; may share immutable backing. |
| `iter(value: bytes)` | `Iter<u8>` | Lazy byte-order snapshot with `O(1)` construction and linear traversal. |
| `concat(parts: Array<bytes>)` | `bytes` | Ordered bulk assembly with checked total size; `O(part count + output bytes)`. |
| `join(parts: Array<bytes>, separator: bytes)` | `bytes` | Separator between parts only; empty input is empty; the same checked bulk-assembly bound. |
| `starts_with(value: bytes, prefix: bytes)`, `ends_with(value: bytes, suffix: bytes)` | `bool` | Exact byte comparison; empty prefix/suffix matches. |
| `find(value: bytes, pattern: bytes)`, `rfind(value: bytes, pattern: bytes)` | `Option<usize>` | First/last starting byte offset; absent is `None`. Empty pattern matches at `0` / `len(value)` respectively. |
| `contains(value: bytes, pattern: bytes)` | `bool` | Equivalent to `find(...).is_some()`; no text decoding. |

### 9.9 Bit Sets

`std.collections.BitSet` represents a fixed universe [0, size), with immutable
value semantics. Let w be its number of storage words and k its set-bit count.

| API | Result | Contract / Cost |
|---|---|---|
| `BitSet.new(size: usize)` | `BitSet ![]` | All bits clear; zero-size universe is valid; O(w). |
| `BitSet.from_indices(size: usize, indices: Iter<usize>)` | `BitSet ![Error<IndexError>]` | Insert checked indices; duplicates harmless; O(w + input count). |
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
| `BoundedDeque<T>.new(capacity: usize, overflow: OverflowPolicy = Reject)` | `BoundedDeque<T> ![Error<CollectionError>]` | Positive capacity; zero is InvalidCapacity. |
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

`Iterable<T>.iter(self) -> Iter<T> ![]` produces a pure lazy snapshot. `Iter<T>.next() -> Option<(T, Iter<T>)> ![]` returns an item/remainder or None at exhaustion. Reuse repeats the observation, not a shared mutable cursor; captured bindings cannot violate this rule. Adapters defer callbacks/output until consumption; effectful callbacks use section 10.2. Finite inputs remain finite and inherited limits apply.

| `Iter<T>` API | Return Type | Contract |
|---|---|---|
| `empty()` | `Iter<T> ![]` | Empty iterator. |
| `once(value: T)`, `repeat_n(value: T, count: usize)` | `Iter<T> ![]` | One item / a finite repeated value; preserve value-copy and affine restrictions; O(1) cursor state. |
| `init(count: usize, f: usize -> T ![])` | `Iter<T> ![]` | Lazy indexed generation; no callback at construction, increasing indices when consumed. |
| `unfold<S>(state: S, step: S -> Option<(T, S)> ![])` | `Iter<T> ![]` | Explicit state transition; None ends the sequence. Reusing an iterator repeats the same observation; no shared mutable cursor. |
| `peek()` | `Option<T> ![]` | Observe the next element without returning a different cursor. May recompute pure work; not an implicit memoization promise. |
| `scan<A, U>(initial: A, step: (A, T) -> (A, U) ![])` | `Iter<U> ![]` | Thread explicit accumulator state, emitting one U per input; does not emit initial itself. |
| `Iter<Iter<U>>.flatten()` | `Iter<U> ![]` | Concatenate in outer/inner order, equivalent to flat_map(identity). |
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
| `Iter<(A, B)>.unzip()` | `(Array<A>, Array<B>) ![]` | One traversal, preserving both component orders; O(n) work/storage. |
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

This retains `Error<IOError>` and requested `Console.stdout_write`, despite default console handling.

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

These `std.collections` flows use Iter without collecting input; patterns are finite Array snapshots, positions are element ordinals. Predicate search uses Iter.find/position/any/all (section 10.2).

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
| `Option<T>.is_some()`, `is_none()` | `bool` | Inspect the variant. |
| `Option<T>.unwrap()` | `T` | `Some` payload; `None` calls non-returning `abort`. It is not an error handler or Result conversion. |
| `Option<T>.unwrap_or(default: T)` | `T` | Payload or supplied value; ordinary eager argument evaluation applies. |
| `Option<T>.unwrap_or_else<effect E>(fallback: () -> T ![E])` | `T ![E]` | Evaluate fallback only on `None`. |
| `Option<T>.map<U, effect E>(f: T -> U ![E])` | `Option<U> ![E]` | Transform only `Some`. |
| `Option<T>.and_then<U, effect E>(f: T -> Option<U> ![E])` | `Option<U> ![E]` | Bind only `Some`; do not introduce a nested Option. |
| `Option<T>.filter<effect E>(predicate: T -> bool ![E])` | `Option<T> ![E]` | Keep `Some` only if its predicate succeeds. |
| `Option<T>.or_else<effect E>(fallback: () -> Option<T> ![E])` | `Option<T> ![E]` | Call fallback only on `None`. |
| `Option<T>.ok_or<F>(error: F)` | `Result<T, F>` | `Some` becomes `Ok`; `None` becomes `Err`. Error data is an eagerly evaluated argument. |
| `Option<T>.ok_or_else<F, effect E>(error: () -> F ![E])` | `Result<T, F> ![E]` | Construct error data only on `None`. |
| `Option<T>.zip<U>(other: Option<U>)` | `Option<(T, U)>` | `Some` only when both inputs are `Some`; argument evaluation is eager. |
| `Option<Option<T>>.flatten()` | `Option<T>` | Remove one Option layer; either `None` becomes `None`. |
| `Option<Result<T, F>>.transpose()` | `Result<Option<T>, F>` | `None` becomes `Ok(None)`; `Some(Ok(v))` becomes `Ok(Some(v))`; `Some(Err(e))` becomes `Err(e)`. |
| `Result<T, F>.is_ok()`, `is_err()` | `bool` | Inspect the variant. |
| `Result<T, F>.unwrap()` | `T` | `Ok` payload; `Err` calls `abort`; it does not re-perform `Error<F>`. |
| `Result<T, F>.unwrap_or(default: T)` | `T` | Payload or supplied value; argument evaluation is eager. |
| `Result<T, F>.unwrap_or_else<effect E>(fallback: F -> T ![E])` | `T ![E]` | Call fallback with error data only on `Err`. |
| `Result<T, F>.map<U, effect E>(f: T -> U ![E])` | `Result<U, F> ![E]` | Transform only `Ok`; preserve `Err`. |
| `Result<T, F>.map_err<G, effect E>(f: F -> G ![E])` | `Result<T, G> ![E]` | Transform only `Err`; preserve `Ok`. |
| `Result<T, F>.and_then<U, effect E>(f: T -> Result<U, F> ![E])` | `Result<U, F> ![E]` | Bind only `Ok`. |
| `Result<T, F>.or_else<G, effect E>(f: F -> Result<T, G> ![E])` | `Result<T, G> ![E]` | Recover only `Err`. |
| `Result<T, F>.ok()`, `err()` | `Option<T>`, `Option<F>` respectively | Keep the selected payload or return `None`. |
| `Result<Result<T, F>, F>.flatten()` | `Result<T, F>` | Remove one Result layer with the same error type; preserve the first `Err`. |
| `Result<Option<T>, F>.transpose()` | `Option<Result<T, F>>` | `Ok(None)` becomes `None`; `Ok(Some(v))` becomes `Some(Ok(v))`; `Err(e)` becomes `Some(Err(e))`. |

`Some`/`None` and `Ok`/`Err` remain the existing enum constructors. Empty
escaping rows do not imply that `unwrap` returns on every input or that a
callback is non-suspending. Lazy fallback APIs must not evaluate the unselected
branch, and must retain its checked may-effect upper bound in the callable's
contract without pretending that it executed.

## 13. Time And Randomness

### 13.1 Time Values And Arithmetic

`std.runtime.time` is the canonical module; clocks/deadlines are not calendar
or timezone APIs. Pure conversions return Result data; observed time and waits
use Clock actions. Existing `WallTime(Duration)` limits use the same Duration.

| Public Type | Definition / Invariant |
|---|---|
| `Duration` | Value record `{ millis: u128 }`; nonnegative elapsed milliseconds. Zero is valid. |
| `Time` | Value record `{ unix_millis: i128 }`; UTC milliseconds relative to the Unix epoch, including earlier dates. Not a monotonic deadline. |
| `Instant` | Opaque monotonic sample tied to one clock domain/run. Not ordinary serializable or cross-run comparable data. |
| `TimeError` | Enum: `Overflow`, `InvalidOrder`, `ClockMismatch`, `Unavailable`, `Host(string)`. |

| `std.runtime.time` API | Result | Contract |
|---|---|---|
| `Duration.from_millis(value: u128)` | `Duration ![]` | Exact construction. |
| `Duration.from_seconds(value: u128)` | `Result<Duration, TimeError> ![]` | Checked multiplication by 1000. |
| `Duration.as_millis()`, `as_seconds()` | `u128 ![]` | Milliseconds / whole seconds rounded down. |
| `Duration.checked_add(other: Duration)`, `checked_sub(other: Duration)`, `checked_mul(factor: u128)` | `Result<Duration, TimeError> ![]` | Overflow fails; negative subtraction is `InvalidOrder`. |
| `Time.checked_add(duration: Duration)`, `checked_sub(duration: Duration)` | `Result<Time, TimeError> ![]` | Exact timestamp arithmetic or `Overflow`. |
| `Time.since(earlier: Time)` | `Result<Duration, TimeError> ![]` | Nonnegative elapsed wall time; reversed order fails. Not suitable for timeout enforcement. |
| `Instant.since(earlier: Instant)` | `Result<Duration, TimeError> ![]` | Reject different clock domains or reversed samples. |
| `now()` | `Time ![Error<TimeError>]` | Request/default-handle `Clock.now`; wall time may move backwards. |
| `monotonic()` | `Instant ![Error<TimeError>]` | Request/default-handle `Clock.monotonic`; samples do not decrease within a domain. |
| `elapsed(start: Instant)` | `Duration ![Error<TimeError>]` | Read monotonic time and validate its relation to `start`. |
| `sleep(duration: Duration)` | `unit ![Error<TimeError>]` | Request/default-handle `Clock.sleep`; suspend the current task without blocking the scheduler. |

| Time Boundary | Rule |
|---|---|
| Sleep / deadlines | Timer uses monotonic time; wake no earlier than the requested duration unless cancelled. Actual wake may be later. Zero completes without a delay; it is not a guaranteed yield. |
| Inheritance | Local timeouts only shorten the parent deadline. Partial progress/retry cannot reset the enclosing deadline or budget. |
| Cancellation | Keeps structured unwind semantics; no successful timer completion is forged. Catching an incidental adapter error cannot uncancel the scope. |
| Replay | Record clock observations and wake decisions; replay uses them, not current wall time. A saved wall timestamp cannot recreate a live Instant. |
| Precision | Millisecond API precision does not promise millisecond scheduler latency. Calendar parsing, timezone and business-day arithmetic belong in separate packages. |

### 13.2 Seeded And Secure Randomness

`std.random` separates deterministic value computation from external entropy.
`Rng` is a value-semantic, non-cryptographic generator; copying it copies its
sequence position, not a shared mutable source.

| Public Type / Action | Definition / Invariant |
|---|---|
| `Rng` | Opaque ordinary value holding algorithm/version and state; no live host resource. |
| `RandomError` | Enum: `InvalidRange`, `Unavailable`, `Host(string)`. |
| `Random.entropy(count: usize) -> bytes` | Standard action for protected platform entropy. It is not a Time or Secret action, and adds no source keyword. |

| `std.random` API | Result | Contract |
|---|---|---|
| `Rng.new(seed: u64)` | `Rng ![]` | Deterministic seed initialization; no implicit clock/entropy request. |
| `Rng.next_u64()` | `(Rng, u64) ![]` | Return successor state and the next 64-bit pseudorandom word. |
| `Rng.next_f64()` | `(Rng, f64) ![]` | Uniform choice from the 53-bit grid in [0, 1); never one. |
| `Rng.int_range<I ~ std.math.Integer>(lower: I, upper: I)` | `Result<(Rng, I), RandomError> ![]` | Uniform half-open interval by rejection sampling; reject `lower >= upper`. Do not use biased modulo reduction. |
| `Rng.choose<T>(values: Array<T>)` | `(Rng, Option<T>) ![]` | Uniform index; empty input returns unchanged state and `None`. |
| `Rng.shuffle<T>(values: Array<T>)` | `(Rng, Array<T>) ![]` | Value-preserving unbiased permutation; preserve original input; linear swaps/draws in expectation. |
| `secure_bytes(count: usize)` | `bytes ![Error<RandomError>]` | Request/default-handle `Random.entropy`; exact byte count from the platform cryptographic source, or failure. Zero returns empty without requesting entropy. |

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
| Normal return | Release everything; cleanup failure raises `ResourceError.CleanupFailed`. |
| Failure / finish / cancellation | Preserve the primary outcome, continue cleanup and attach cleanup failures as trace diagnostics. |
| Authority | Recheck actions/provenance/specs; deny unauthorized remote flush/protocol work but still dispose locally and record denial. |
| Observability | Scope summaries include requested close/flush actions and failures, including implicit cleanup. |
| Limits | Bounded cleanup allowance, not renewed application budget; forced termination promises neither remote cleanup nor durability. |
| Extension | Standard release registration is checked; naming a library method `close` cannot forge ownership/evidence. |

### 14.2 Stream And Transport Values

| Type / Configuration | Public Contract |
|---|---|
| `std.stream.ByteLimit` | Record `{ bytes: usize }`; zero allowed; counts bytes, not tokens. |
| `std.stream.Timeout` | Alias of `std.runtime.time.Duration`; `None` preserves parent deadlines. |
| `std.net.tcp.Host` | Opaque hostname/IP. `Host.parse(text: string) -> Result<Host, NetworkError> ![]` rejects empty input, schemes, paths and embedded ports without DNS. `to_string() -> string ![]` returns canonical spelling. |
| `std.net.tcp.Port` | Opaque port. `Port.new(value: u16) -> Result<Port, NetworkError> ![]` accepts 1..65535; `value() -> u16 ![]`. |
| `std.tls.Host` | Re-export of `std.net.tcp.Host`, not a distinct nominal type. |
| `std.net.tcp.NetworkError` | Record `{ code: string, message: string }`; redacted diagnostic message. Stable codes: invalid_input, resolve_failed, refused, timed_out, unavailable, host. |
| `std.tls.TlsError` | Same record shape; codes: invalid_config, busy, certificate, hostname, protocol, timed_out, host. Never fall back to plaintext. |
| `TcpOptions` | Record `{ timeout: Option<Timeout>, nodelay: bool }`; `DefaultTcpOptions` is `{ timeout = None, nodelay = true }`. |
| `TlsVersion` / `TlsTrust` | Enums `V12, V13` / `Platform, Bundle(bytes)`; bundles contain public trust anchors, not secret client keys. |
| `TlsConfig` | Record `{ timeout: Option<Timeout>, minimum: TlsVersion, trust: TlsTrust, alpn: Array<string> }`; `DefaultTlsConfig` uses None, V12, Platform and an empty ALPN list. |
| TLS validation | Check certificate chain/server identity. Empty ALPN promises no protocol; unsupported requested negotiation raises `TlsError`. |

Connect/handshake default to `DefaultTcpOptions`/`DefaultTlsConfig`; DNS/connect and handshake each share one whole-operation timeout within the parent deadline.

| Additional `std.stream` API | Result | Requested Action / Contract |
|---|---|---|
| `read_exact<S ~ ByteStream>(stream: S, count: usize, timeout: Option<Timeout> = None)` | `bytes ![Error<StreamError>]` | `Stream.read<S>`; exactly count or `UnexpectedEof`, without restoring consumed bytes. Zero checks open/readable, then skips I/O. |
| `write_all<S ~ ByteStream>(stream: S, body: bytes, timeout: Option<Timeout> = None)` | `unit ![Error<StreamError>]` | `Stream.write<S>`; whole-write deadline, no rollback on partial failure. |
| `flush<S ~ ByteStream>(stream: S, timeout: Option<Timeout> = None)` | `unit ![Error<StreamError>]` | `Stream.flush<S>`; bounded adapter flush, not remote acknowledgment/durability. |

`StreamError` adds `UnexpectedEof`, `Busy`, `UnsupportedOperation` (including file-mode violations). `ByteStream` promises neither both access modes nor unchecked casts/subtyping.

| Same-Resource Operations | Required Admission Rule |
|---|---|
| Two reads, or two writes | Atomically reject the later overlapping call with Busy across aliases; no input splitting or write interleaving. |
| TCP/TLS read plus write | Permit one of each; applications control protocol ordering. |
| FileStream read plus write | Reject overlap on its shared cursor. Separate opens have separate cursors, not separate region authority/conflict checks. |
| Compound operation | Hold the read slot throughout `read_exact`/`read_until_limit`, write slot throughout `write_all`/`flush`, including internal chunks. |
| Close | Atomically close, wake waiters and release. Idempotent, never Busy; no fabricated successful I/O after closure. |
| TLS upgrade | Require idle I/O; ownership/failure rules follow section 14.1. |
| Cancellation | Unwind releases slots; local errors cannot clear enclosing cancellation. |
| Analysis / ordering | Never auto-parallelize known conflicts; explicit overlap keeps runtime guards and trace-visible admission order. No global serialization of separate resources. |

### 14.3 Filesystem Lifecycle And Bounded Operations

`std.fs` and `std.runtime.error` re-export the same nominal `std.io.IOError`, not independent same-named enums.

| Supporting Type | Contract |
|---|---|
| `IOError` | Same [canonical enum](03-agents-tools-prompts-memory.md#24-standard-io), including Busy; no filesystem-specific redeclaration. |
| `FileMode` | Enum: `Read`, `WriteTruncate`, `Append`, `ReadWrite`, `CreateNew`. |
| `FileStream<R>` | Opaque region-indexed handle `~ ByteStream`; section 14.1 governs ownership/aliases. |
| `FsStat` | Record `{ is_file: bool, is_dir: bool, len: u64 }`; resolved-target flags and byte length; directories report zero, not entry count. |

Below, `R ~ std.fs.Region`; path guards and residual `Error<IOError>` apply.

| `std.fs` API | Result | Requested Action / Contract |
|---|---|---|
| `open<R ~ Region>(path: WorkspacePath<R>, mode: FileMode)` | `FileStream<R> ![Error<IOError>]` | Perform one `Fs.open<R>`. Its required filesystem authority depends on the mode as specified below. |
| `read_bytes_limited<R ~ Region>(path: WorkspacePath<R>, max_bytes: usize)` | `bytes ![Error<IOError>]` | `Fs.read<R>`; inclusive cap despite stat/read races; excess raises LimitExceeded, not truncation. |
| `list_limited<R ~ Region>(path: WorkspacePath<R>, max_entries: usize, max_bytes: usize)` | `List<WorkspacePath<R>> ![Error<IOError>]` | `Fs.list<R>`; cap entry count and UTF-8 bytes of relative names; no successful partial listing. |
| `create_dir<R ~ Region>(path: WorkspacePath<R>, recursive: bool = false)` | `unit ![Error<IOError>]` | `Fs.create_dir<R>`; existing directory succeeds, other targets fail; nonrecursive needs existing parents. |
| `rename<R ~ Region>(source: WorkspacePath<R>, destination: WorkspacePath<R>)` | `unit ![Error<IOError>]` | `Fs.rename<R>`; same region, no destination replacement/cross-device copy fallback. |
| `remove_file<R ~ Region>(path: WorkspacePath<R>)` | `unit ![Error<IOError>]` | `Fs.remove_file<R>`; unlink file/link, not its target; missing raises NotFound. |
| `remove_dir<R ~ Region>(path: WorkspacePath<R>)` | `unit ![Error<IOError>]` | `Fs.remove_dir<R>`; empty directories only; recursive deletion needs explicit checked traversal. |
| `sync<R ~ Region>(file: FileStream<R>)` | `unit ![Error<IOError>]` | `Fs.sync<R>`; request backend stable-storage synchronization or Unsupported, not merely flush user buffers. |

| Open / Mutation Boundary | Rule |
|---|---|
| Read | Existing file, read-only; no creation. |
| WriteTruncate / Append | Create if missing; respectively truncate on open / place each accepted write at current end. Append does not imply atomic multi-write records. |
| ReadWrite | Existing file, no truncation or creation. |
| CreateNew | Atomically create a missing file for writing; existing target is AlreadyExists. |
| Close / durability | Close does not fsync; atomic_replace is visibility atomicity, not crash durability. |
| Failure | Report partial/uncertain effects; no automatic write/append/rename/delete retry. |
| Provenance | FileStream I/O retains originating FileIO region authority, even after type erasure. |

#### File open action, handler matching and admission

The action belongs to `std.effects.Fs`. The public flow in `std.fs` performs it directly.

```etas
@default_handler
action open<R ~ std.fs.Region>(path: std.fs.WorkspacePath<R>, mode: std.fs.FileMode)
    -> std.fs.FileStream<R> ![Error<std.io.IOError>];

// In module std.fs
public flow open<R ~ Region>(path: WorkspacePath<R>, mode: FileMode)
    -> FileStream<R> ![Error<IOError>] {
    return perform std.effects.Fs.open<R>(path, mode);
}
```

`R` selects a static region; `mode` is payload. The nearest matching `Fs.open<R>` arm handles all its modes, may branch on mode, resume an exact-mode handle, finish or fail. Other actions/regions do not intercept it. Only unmatched requests automatically use the default; forwarding retains admission checks.

| Actual mode | Authority required for this region |
|---|---|
| `Read` | `Fs.read<R>` |
| `WriteTruncate`, `Append`, `CreateNew` | `Fs.write<R>` |
| `ReadWrite` | Both `Fs.read<R>` and `Fs.write<R>` |

| Open Boundary | Rule |
|---|---|
| Grants | The mode table supplies positive grants; `Fs.open<R>` alone grants neither right. Denial of open/any required right overrides broader grants. Check the same region, target and active policy before any open/create/truncate or publication; failed ReadWrite admission leaves the file untouched, with no partial/downgraded handle. |
| Summaries / trace | One requested open plus required authority. Unknown modes conservatively need both rights statically; runtime uses actual mode, including direct perform. Record region/mode/rights/outcome; rights are admission facts, not byte-transfer events or evidence of transfers. |
| Handles / failures | Check containment and section 14.1 registration before exposure. Handler results retain identity, region, owner and exactly the requested mode (Read cannot resume ReadWrite); later I/O rechecks mode/provenance/current boundary. Interpretation grants no authority. Denials retain existing diagnostics; host failures raise `Error<IOError>`. |

### 14.4 Effectful Pull Sources

`Source<T, E>` is a managed cursor, not repeatable `Iter<T>`. E includes release work; G below denotes the inferred union of E and callback row F, not source syntax.

| Public Type | Definition / Contract |
|---|---|
| `Source<T, effect E>` | Opaque owner/state/pull/release resource with latent action/effect/capture summaries; no serialization or cursor cloning. |
| `SourceError` | Enum: `Busy`, `Closed`, `InvalidChunkSize(usize)`, `InvalidLineLimit(usize)`, `LineTooLong`, `InvalidUtf8`. |
| Source aliases | Share cursor advancement; overlapping next fails Busy. |

| `std.stream` API / Method | Result Scheme | Contract |
|---|---|---|
| `unfold<S, T, effect E>(state: S, step: S -> (S, Option<T>) ![E], release: S -> unit ![E])` | `Source<T, E> ![]` | Register with active owner; E covers both callbacks, neither runs at construction. |
| `from_iter<T>(items: Iter<T>)` | `Source<T, E> ![]`, E empty | Adapt lazily to one managed cursor; original iterator stays pure. |
| `chunks<S ~ ByteStream>(stream: S, size: usize, timeout: Option<Timeout> = None)` | `Source<bytes, E> ![Error<SourceError>, Error<StreamError>]` | E is residual read/close `Error<StreamError>`; positive size, items of 1..size bytes, end at EOF. |
| `lines<S ~ ByteStream>(stream: S, max_line_bytes: usize, timeout: Option<Timeout> = None)` | `Source<string, E> ![Error<SourceError>, Error<StreamError>]` | Same E; positive bound, strict UTF-8. Strip LF/CRLF; permit empty lines and one final nonempty unterminated line. |
| `Source<T, E>.next()` | `Option<T> ![E, Error<SourceError>]` | None means exhausted, not transport failure. Commit successor state before delivering an item. |
| `Source<T, E>.close()` | `unit ![E, Error<SourceError>]` | Idempotent disposal; release at most once, without draining. |
| `map<U, effect F>(f: T -> U ![F])` | `Source<U, G> ![Error<SourceError>]` | Transfer idle open input; one callback per pulled item. |
| `filter<effect F>(predicate: T -> bool ![F])` | `Source<T, G> ![Error<SourceError>]` | Same transfer; pull until a match/EOF, no unbounded prefetch. |
| `take(count: usize)` | `Source<T, E> ![Error<SourceError>]` | Same transfer; close at bound. Zero skips pulls but still disposes when consumed/closed. |
| `collect(max_items: usize)` | `Array<T> ![E, Error<SourceError>]` | Return at most max_items, then close; no EOF proof. Zero closes without pulling. |
| `for_each<effect F>(f: T -> unit ![F], max_items: usize)` | `unit ![E, F, Error<SourceError>]` | Sequential callbacks; same prefix bound/cleanup. |
| `fold<A, effect F>(initial: A, f: (A, T) -> A ![F], max_items: usize)` | `A ![E, F, Error<SourceError>]` | Accumulate in input order, then close; no rollback of external effects. |

| Source Boundary | Required Rule |
|---|---|
| Summaries / optimization | Preserve owner/E/requested/default/callback facts through imports, containers and adapters. Construction invokes no callbacks/I/O; consumption/close exposes them. Cursor allocation/transfers retain dependencies: empty rows permit no pure duplication, memoization or reordering. |
| Transfer | chunks/lines require idle open streams and take operational ownership, including close; raw aliases cannot bypass buffering. map/filter/take similarly transfer cursors; prior views fail Closed. |
| EOF / close | EOF releases once and future next returns None; explicit close makes next fail Closed. Admission Busy/Closed neither advances nor disposes other active work. |
| Step failure | Preserve typed failure, dispose, attach cleanup diagnostics; no retry of partial reads/callbacks. Later next fails Closed. |
| Exit / cancellation | Terminal consumers dispose on success/error/bound/unwind; otherwise owner cleanup applies. Collectors cannot outlive their scope. |
| Backpressure / timeout | next performs only work needed for an item, with no detached producer. filter retains budgets. Timeout covers a whole logical pull/line, not each chunk; parent deadlines never reset. |
| Line framing | max_line_bytes excludes LF/CRLF; excess raises LineTooLong. Buffer only that cap plus bounded transport lookahead. |
| Concurrent close | Mark disposed, cancel/wake pull, release its final state once. Late completion cannot publish/resurrect. |
| Async / iteration | Pull/release may suspend without holding caller var-self access. Source is not pure Iterable: explicit consumers only, no implicit for/Iter conversion hiding I/O. |

### 14.5 Managed PTY Sessions

`std.host.command` owns these APIs, re-exported by `std.command`. PTY is a managed terminal resource, not a keyword or pipe-mode flag. Applications handle keyboard encoding/window events/rendering; Etas handles I/O, sandboxing and lifecycle. Unsupported backends cannot substitute pipes.

| Public Type | Definition / Contract |
|---|---|
| `Command` | Reuse argv/env/cwd; reject any `with_stdin`, even empty. |
| `PtySize` | Record `{ cols: usize, rows: usize }`; positive, backend-representable character-cell counts. |
| `PtyHandle` | Private managed handle; aliases share terminal/cursor/provenance/owner. No raw descriptor, serialization, `close_stdin` or implicit ByteStream conversion. |
| `ExitStatus` | Enum: `Code(i32)`, `Signal(i32)`; preserve signal termination where supported, never reduce it to `-1`. |
| `PtyEvent` | Enum: `Output(bytes)`, `Exited(ExitStatus)`, `Stopped`; separate from CommandEvent. Stopped means explicit job termination, not job-control suspension. |
| `PtyError` | Record `{ code: string, message: string }`; redacted message; codes: invalid_input, busy, closed, unsupported, io, output_incomplete, cleanup_failed, permission_denied. |

All results retain `![Error<PtyError>]` under default handling. Corresponding `std.effects.Command` actions have identical arguments/results, with method receiver first as `handle: PtyHandle`. `<S>` selects the originating sandbox, `_` when statically unknown; handles are payloads. [Command Sandboxing](06-effect-system-and-inference.md#3-command-sandboxing) defines authority and retained requested-action facts.

| Public API / Method | Result | Requested Action | Contract |
|---|---|---|---|
| `start_pty(command: Command, sandbox: SandboxProfile, size: PtySize)` | `PtyHandle` | `Command.start_pty<S>` | Validate and initialize terminal/size before child execution (Unix: controlling terminal, all three standard descriptors attached). Section 14.1 governs registration/partial-failure cleanup. |
| `PtyHandle.read(max_bytes: usize)` | `PtyEvent` | `Command.read_pty<S>` | Positive bound; await 1..max_bytes bytes, terminal state or failure. Stdout/stderr merge with echo/terminal transformations; no source-write boundaries. |
| `PtyHandle.write(data: bytes)` | `unit` | `Command.write_pty<S>` | Accept all bytes, without newline; no child-processing acknowledgment. Partial failure is possible, never auto-resend. |
| `PtyHandle.resize(size: PtySize)` | `unit` | `Command.resize_pty<S>` | Update dimensions/notify the foreground job as the platform requires, not promise redraw; distinguish invalid_input/closed/unsupported. |
| `PtyHandle.stop()` | `unit` | `Command.stop_pty<S>` | Idempotent; success confirms job termination/reclamation, without consuming output or waiting for its reader. |

| Boundary | Required Behavior |
|---|---|
| Initial mode / environment | Unix starts with canonical input, echo and signals; children may change modes. Other backends document equivalent behavior. Use Command env/TERM, not invented renderer capabilities or inherited secrets. |
| Terminal bytes | Ctrl-C interrupts only when enabled/mapped, otherwise may be data; never translate it into stop. No synthetic EOF/half-close. Chunks need not align with UTF-8, lines or escape sequences. |
| Concurrent access | One reader and one writer across aliases; second same-direction call fails busy. They may overlap each other and resize/stop. Stop must progress despite blocked writes/backend waits; pending reads still receive output/outcome. |
| Buffering | Finite host-configured output buffer; backpressure when full. Cleanup drains within byte/time bounds without waiting for a consumer; truncation reports output_incomplete. |
| Completion | Deliver buffered/drained output before terminal events. Root exit cleans up owned descendants before Exited. Fix one outcome; later stop cannot rewrite it. Repeated reads return it without duplicate bytes or blocking. |
| Failures | Retained output precedes terminal I/O/drain errors, not a false complete Exited/Stopped. Killing cannot recover unflushed child buffers. Failed cleanup raises cleanup_failed. |
| Ownership / cancellation | Section 14.1 cleans all owned job groups even without a reader. After stop, bounded output/status remains readable until owner exit; live write/resize fails closed. Local cancellation releases I/O slots without discarding undelivered buffered output; handlers cannot clear enclosing cancellation/budget termination. |
| Privacy / replay | Trace identity/action/size/byte counts/outcome. Raw input AND output capture is protected opt-in: echo can reveal secrets. Metadata alone cannot replay contents; missing recordings never silently trigger re-execution. |
| Reconnection | Not specified: future reconnect/detach must preserve lifetime, original/current authority intersection, single-consumer rules, bounded retention and explicit gaps. IDs grant no authority. |
| Conformance | Check initial terminal attachment/size, pending-read plus input/resize, mode-dependent Ctrl-C, final unterminated output, abnormal exit, Busy/Closed/Unsupported, full-buffer stop and descendant cleanup. |

Platform references: [Unix PTYs](https://man7.org/linux/man-pages/man7/pty.7.html), [terminal modes](https://man7.org/linux/man-pages/man3/termios.3.html), [ConPTY](https://learn.microsoft.com/en-us/windows/console/creating-a-pseudoconsole-session). These contracts do not claim backend availability.

### 14.6 Current Terminal Sessions

`std.terminal` controls the user's terminal, not a child PTY; EDK owns ANSI encoding, layout, widgets, diffs and animation.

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

| Full API | Result Under Standard Handling | Requested Action / Contract |
|---|---|---|
| `std.io.is_terminal(stream: StandardStream)` | `bool ![Error<IOError>]` | `Console.is_terminal`; non-mutating check; redirects return false, inspection failures raise. |
| `std.terminal.open(options: TerminalOptions = DefaultTerminalOptions)` | `TerminalSession ![Error<TerminalError>]` | `Terminal.open`; admit, save modes, register per 14.1 before exposure; roll back partial setup. |
| `std.terminal.close(session: TerminalSession)` | `unit ![Error<TerminalError>]` | `Terminal.close`; idempotently wake waiters, restore and release; report restoration failure. |
| `std.terminal.size(session: TerminalSession)` | `TerminalSize ![Error<TerminalError>]` | `Terminal.size`; query current cells, not pixel/font metrics. |
| `std.terminal.capabilities(session: TerminalSession)` | `TerminalCapabilities ![Error<TerminalError>]` | `Terminal.capabilities`; observed support and enabled modes; no permission grant. |
| `std.terminal.configure(session: TerminalSession, modes: TerminalModes)` | `unit ![Error<TerminalError>]` | `Terminal.configure`; preserve original snapshot. Suspended restores it, pauses decoding/releases active I/O, retaining owner registration. |
| `std.terminal.read_event(session: TerminalSession, timeout: Option<std.runtime.time.Duration> = None)` | `Option<TerminalEvent> ![Error<TerminalError>]` | `Terminal.read_event`; None input waits indefinitely; zero polls. None result means local timeout only, never parent cancellation/deadline; EOF/close/failure raise. |
| `std.terminal.write(session: TerminalSession, data: bytes)` | `unit ![Error<TerminalError>]` | `Terminal.write`; exact bytes to this endpoint, no newline; partial failure is possible, no automatic resend. |
| `std.terminal.flush(session: TerminalSession)` | `unit ![Error<TerminalError>]` | `Terminal.flush`; flush buffers, not proof of display completion or frame atomicity. |
| `std.terminal.with_suspended<R, effect E>(session: TerminalSession, body: () -> R ![E])` | `R ![E, Error<TerminalError>, Error<std.resource.ResourceError>]` | Configure Suspended, run body in fresh resource scope, restore active modes while owner is live, otherwise clean up. Preserve primary failure/attach recovery failures; no extra action/authority. |

std.effects.Terminal actions match wrapper parameters/results, without defaults. Standard handlers retain the shown errors. Handles/targets are payloads, not selectors. Suspended I/O fails Busy; reacquisition can fail on competing ownership. Redraw after resumption; never reactivate cancelled scopes.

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
| Exclusive use | One active session/reader per endpoint across aliases; competing Console input fails IOError.Busy. Waiting input cannot block output/size/close. Serialize whole session writes; other Etas output shares ordering or fails Busy. Redirect logs; external processes are outside this guarantee. |
| Decoding / bounds | Preserve partial UTF-8/escape/paste across read timeout/cancellation; escape timeout is separate. Invalid/oversized input and queue overflow fail explicitly. Only consecutive resize/motion samples may coalesce; never silently drop keys/buttons/paste. |
| Protocol support | Negotiate reports; never invent unsupported release/repeat/gestures. Legacy paste may be keys; Esc is timing-dependent. Consume query replies internally, not as keys. |
| Configuration failure | Validate first; restore prior active modes on failure. Failed restoration raises RestoreFailed and retains cleanup duties. |
| Lifetime | Return/error/finish/cooperative cancellation restore saved OS modes and undo managed protocol changes. No promise for unknowable prior VT state or SIGKILL/crash. Close interrupts I/O and releases input claims even on failure. |
| Suspension | Atomically pause input, wake pending reads with Busy and preserve queued/partial input; body resources close before reacquisition. No invented suspended-period events. Raw Ctrl-C is a key, not termination; external cancellation persists. |
| Privacy / safety | Protected opt-in raw recording. Paste is data, not execution. Escape untrusted text controls; raw VT output is not a clipboard/security isolation boundary. |
| Animation | Monotonic deadlines plus read_event remaining-frame timeout; check even during event bursts. Reuse Clock/Async, not Tick. EDK owns batching/diffs/gestures; supported synchronized updates are not transactions. |

Conformance covers redirects, all event kinds, bounds, concurrent I/O, partial decoding/timeouts, ordering and restoration. References: [Crossterm](https://docs.rs/crossterm/latest/crossterm/event/index.html), [keyboard protocols](https://sw.kovidgoyal.net/kitty/keyboard-protocol/), [Windows VT](https://learn.microsoft.com/en-us/windows/console/console-virtual-terminal-sequences).

### 14.7 Scoped Review of Foreground Commands

`std.command.review(commands: Array<Command>) -> bool ![std.effects.Approval]` asks the Host
to review one nonempty list of `Command.run` operations in the default command
sandbox. Run the review and its consumers in the same structured task scope.
The official CLI uses the configured approval mode. In prompt mode it displays
one numbered list with the resolved workspace, argv, environment and stdin of
each command and reads one decision from the terminal. An explicit denial by
any member's policy rejects the batch before a prompt or dispatch.

```etas
let completed = std.task.run((scheduler: std.task.Scheduler) => {
    let status = std.command.Command.new("/usr/bin/git", ["status", "--short"]);
    let diff = std.command.Command.new("/usr/bin/git", ["diff", "--stat"]);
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
workspace with `Command.with_cwd`. Handle scope cancellation through the same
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

| `StorageError.code` | Meaning |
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
| `Store<K, V>.get(key: K)` | `Option<V> ![Error<StorageError>]` | `Memory.read<R>`; None only for absent key, never backend failure. |
| `get_entry(key: K)` | `Option<MemoryEntry<K, V>> ![Error<StorageError>]` | Value and version from the same read. |
| `contains(key: K)` | `bool ![Error<StorageError>]` | Same existence/failure semantics as get. |
| `page(cursor: Option<MemoryCursor>, page_size: u32)` | `MemoryPage<K, V> ![Error<StorageError>]` | `Memory.read<R>`; positive entry bound, None starts a scan. A changed snapshot invalidates the cursor rather than silently skipping/duplicating entries. |
| `keys()` | `List<K> ![Error<StorageError>]` | Bounded full scan under inherited storage limits; same snapshot rules as pages. Use page for large stores. |
| `prepare_put(key: K, value: V, condition: WriteCondition)` | `MemoryWriteIntent<K, V> ![Error<StorageError>]` | Validate encoding/target and bind a fresh operation identity; no backend mutation. Retain execution-context identity, not an assumed pure constant. |
| `prepare_delete(key: K, condition: WriteCondition)` | `MemoryWriteIntent<K, V> ![Error<StorageError>]` | Same preparation contract for deletion. |
| `MemoryWriteIntent<K, V>.operation_ref()` | `StorageOperationRef ![]` | Observe the reference before submission so it can be retained for recovery. |
| `MemoryWriteIntent<K, V>.commit()` | `WriteOutcome<MemoryWriteReceipt<K>, MemoryWriteRejection> ![Error<StorageError>]` | `Memory.write<R>`; atomically evaluate the condition and apply this one mutation. Reusing the same intent/reference reconciles/deduplicates, not a second write. |
| `Store<K, V>.reconcile(operation: StorageOperationRef)` | `ReconcileResult<MemoryWriteReceipt<K>, MemoryWriteRejection> ![Error<StorageError>]` | `Memory.read<R>`; query retained evidence without submitting the mutation again. |

| Convenience Mutation On `Store<K, V>` | Condition / Outcome |
|---|---|
| `put(key: K, value: V)`, `upsert(key: K, value: V)` | Any; create or replace. Upsert is an alias, not a read/modify/write callback. |
| `insert(key: K, value: V)` | Missing; existing key is a condition conflict. |
| `update(key: K, value: V)` | Exists; absent key is a condition conflict. |
| `put_versioned(key: K, value: V, version: MemoryVersion)` | Match the exact version. |
| `delete(key: K)` | Any; absent key is successful no-op. |
| `delete_versioned(key: K, version: MemoryVersion)` | Match the exact version; a mismatch is not successful deletion. |
| All rows above | Return `unit ![Error<StorageError>]`; prepare and commit once, preserving `Memory.write<R>` as requested metadata. Confirmed rejection becomes condition_conflict/rejected error; Unknown becomes outcome_unknown with its operation reference. |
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
| Cross-Store writes | `MemoryWriteBatch.new().add(first).add(next).commit()` submits a nonempty ordered set of prepared puts and deletes to one Memory backend. Members can use different Store types, regions and schemas. Each condition sees the effects of preceding members. A condition conflict or unchanged deletion rejects the batch and rolls back every member. |
| Batch authority | The explicit `Memory.commit_batch(operation, intents)` action can be handled as a unit. Its default requires the batch grant and ordinary write authority and policy admission for each member’s exact region and Store path before any mutation. |
| Batch identity and recovery | `new()` allocates a batch key. `operation_ref()` fingerprints the ordered member identities using BLAKE3 over the UTF-8 prefix `etas.memory.batch.v1` followed by each fixed-width operation key and fingerprint. Retain the prepared batch or its operation reference before dispatch. Resubmitting it returns the original confirmed outcome within the retention window. Reusing its key with different members or order is rejected. |
| Batch evidence | Success returns `MemoryWriteReceipt<bytes>` with the batch operation reference and the first member’s target and revision. Reconcile the batch on that Store. Successful member receipts are also available through their existing references. Conflicts are retained at batch scope. Duplicate members and already submitted member intents cannot start a new batch. After an uncertain acknowledgement, reconcile or resubmit the same batch. |

For example, prepare an order and its audit record using their respective Store codecs, then submit both together.

```etas
let order = Orders.Items.prepare_put(id, value, WriteCondition.Missing);
let audit = History.Log.prepare_put(id, event, WriteCondition.Missing);
let batch = MemoryWriteBatch.new().add(order).add(audit);
let outcome = batch.commit();
```

### 15.3 Deferred Selections

`MemorySelection<V>` is a compiler-known deferred query value, not a pure
`Iter<V>`. It retains store identity, query encoding, limits and latent
requested/error summaries through captures, imports and prompt encoding.

| API | Result | Contract |
|---|---|---|
| `Store<K, V>.scan()` | `MemorySelection<V> ![]` | Describe a full scan without reading it yet. |
| `select(query: MemoryQuery<V>)`, `query(query: MemoryQuery<V>)` | `MemorySelection<V> ![Error<StorageError>]` | Validate the explicit query language/version against the bound store; query is an alias. Arbitrary Q is not accepted without query encoding. |
| `related_to(query: MemoryQuery<V>)` | `MemorySelection<V> ![Error<StorageError>]` | Same explicit encoding contract for a registered similarity query/index. Missing support is unsupported, not an implicit model/embedding call. |
| `MemorySelection<V>.take(count: usize)` | `MemorySelection<V> ![]` | At most count entries; zero selects none. Multiple entry bounds use the minimum. |
| `limit(bound: Limit)` | `MemorySelection<V> ![Error<StorageError>]` | Accept Tokens/ContextTokens as content budgets, not row counts. Other dimensions are invalid here; ordinary enclosing limits still apply. |
| `collect()` | `Array<V> ![Error<StorageError>]` | Execute bounded retrieval, recording `Memory.read<R>`. Each call is a new observation unless explicitly replayed; no hidden cross-call cache. |
| Prompt encoding of a selection | Inferred read/error summary | Materialize under the prompt's resolved measurement context. Missing tokenizer/measurement gives measure_unavailable; no implicit inference or summary generation. |

### 15.4 Session History And Context Publication

`std.agent.session` reuses the storage outcome/error types above.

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
| `with_lease<R, effect E>(config: SessionConfig, body: SessionLease -> R ![E])` | `R ![E, Error<StorageError>]` | `Session.acquire/release`; acquire one exclusive routing lease, run body, release on completion/unwind. Lease cannot escape; existing grants still required. |
| `handoff<R, effect E>(lease: SessionLease, next: SessionLease -> R ![E])` | `R ![E, Error<StorageError>]` | `Session.handoff`; consume the old generation, invoke next with its sole successor. May route that successor to an agent; no old-owner reuse. |
| `history_page(config: SessionConfig, cursor: Option<SessionCursor>, page_size: u32)` | `SessionHistoryPage ![Error<StorageError>]` | `Session.read`; positive bounded page, no implicit session creation or model call. |
| `Conversation.load(config: SessionConfig)` | `Conversation ![Error<StorageError>]` | Load selected history/published context; preserve fence and cursor. Do not catch storage failure and silently abort or create an empty conversation. |
| `SessionConfig.prepare_context(fence: SessionHistoryFence, content: SessionContextContent)` | `StorageOperationRef ![Error<StorageError>]` | Bind exact config/fence/content to an operation; no publication or generated summary. |
| `SessionConfig.publish_context(fence: SessionHistoryFence, content: SessionContextContent, operation: StorageOperationRef)` | `WriteOutcome<SessionContextReceipt, SessionContextRejection> ![Error<StorageError>]` | `Session.publish`; atomic generation/history/context-version validation and publication, or confirmed/unknown outcome. |
| `SessionConfig.reconcile_context(operation: StorageOperationRef)` | `ReconcileResult<SessionContextReceipt, SessionContextRejection> ![Error<StorageError>]` | `Session.reconcile`; resolve evidence without regenerating or republishing content. |

| Session Boundary | Rule |
|---|---|
| Lease failure | Confirmed transfer precedes successor invocation. Unwind releases or revokes the lease; uncertain backend outcomes fence use until reconciled or safely expired. Never assume release succeeded or repeat a handoff blindly. Failed transfer raises a non-resumable storage error. |
| Lease cleanup | On scope exit, including unwinding, a confirmed current generation is released through `Session.release(lease)`. The nearest matching explicit Handler takes precedence over the runtime default. If the last transfer has an uncertain outcome, the host revokes the chain using its scope credential and records the outcome. |
| Lease scope | Standard move/escape checking follows lease values through methods and containers. Ordinary session/message arguments remain copyable; passing them alone is not exclusive handoff. Lease ownership does not alter agent-instance ownership or authorize session reads/writes. |
| Effect coverage | `Session extends Memory`; read/reconcile require history-read authority, publication requires context-write authority. Concrete session ids are runtime payloads, not arbitrary static type selectors. |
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
| `Store<K, V>.with_codecs(key: StorageCodec<K>, value: StorageCodec<V>)` | `Store<K, V> ![]` | Declarative view with checked callback evidence and the same persistent place; no connection, migration or authority change. It does not modify other views. |
| `query<Q ~ StorageData, V>(language: string, version: u32, value: Q, codec: StorageCodec<Q> = std.memory.codec<Q>())` | `MemoryQuery<V> ![Error<StorageError>]` | Validate nonempty language/positive version, encode the payload and raise encoding failure. No backend query executes here; V is inferred from the receiving store. |

| Encoding / Backend Boundary | Rule |
|---|---|
| Defaults | Store operations use key_codec for K and codec for V unless a view installs explicit ones. Declaration of a region is declarative; every executable store use must resolve its codec evidence. Imported summaries preserve that evidence. |
| Standard encoding | Versioned binary data, not JSON/f64 conversion. Preserve integer widths/ranges, float encodings, record/enum identity, field names and logical container order. Match fields independently of construction-expression order. The selected storage-format profile publishes byte layout/test vectors; backend-native serialization is not an interchangeable encoding. |
| Key canonicalization | Key encoding ignores construction order and map/set insertion order where equality ignores them. Stable nominal/schema identity participates in the encoding. No physical addresses or randomized hashes as keys. |
| Schema compatibility | Codec format/version, nominal schema and representation fingerprint are part of the persistent binding. A different view cannot reinterpret existing bytes without compatibility validation or explicit migration. |
| Round trip | Value codecs preserve representation, including float bits and sequence order. Key codecs preserve Eq identity and may normalize irrelevant map/set order. Invalid bytes return a typed storage error; size/depth validation precedes unbounded allocation. |
| Custom code | Ordinary data with private representation can publish a codec from its defining module. Supplying one bypasses neither StorageData restrictions nor validation of decoded values. |
| Query extension | An EDK/application adapter supplies a language/version encoder and matching backend decoder/executor for the declared store. Register this pair in the deployment binding; unknown language/version or wrong result schema is unsupported/schema_mismatch. |
| Query safety | Validate payloads and parameterize database access. A language string or payload never grants raw SQL, network access, secret access or cross-region authority. Retrieval remains Memory.read on the original place. |
| Backend variation | Query languages/index features are explicitly adapter-specific; CRUD and canonical storage contracts remain portable. No implicit embedding/model request on an unsupported similarity query. |

## 16. Scope Boundaries

Only the API contracts specified here are standard. A module name does not
implicitly include further operations.

| Area | Not Specified By This Chapter |
|---|---|
| Specialized data | Graphs, tensors, caches, big integers, decimals and complex numbers. |
| Text and encoding | Additional charsets, hex/base64, endian codecs, JSON schema conversion/exact numbers and JSON size/depth controls. |
| I/O | Bounded line-console input/console flushing outside terminal sessions, server sockets, stream seek/shared duplex adapters, file watching/link metadata, and complete HTTP upgrade/framing-state APIs. |
| External lifecycle | Pipe-process APIs beyond PTY, reconnect/detach, secret rotation and complete browser event deadlines/cancellation. |
| Synchronization | Locks, semaphores and atomics. |
| Persistence | General transaction callbacks, session creation/append/retention administration, and public checkpoint/query/export durability APIs. |
| Domain libraries | HTTP clients, databases, vector search, email and browser automation belong to packages over public std primitives. |

These boundaries do not authorize private host shortcuts or implicit authority.
