# Concurrency

## 1. Scope

Standard combinators and scoped `Async` handlers require no `parallel`, `async`, `await` or `suspend` keywords. Optional `as k` exposes one-shot, scoped continuations. Contracts follow standard symbol identity, not spelling.

## 2. Structured Concurrency

Etas concurrency is structured:

- a concurrent scope owns all child tasks it starts;
- child tasks cannot outlive the scope;
- cancellation, failure, limits, handlers, trace specs, runtime policies, and trace events are scoped;
- a concurrent expression returns only after its children complete, fail, or are
  cancelled;
- no background task is silently detached by default.

The program entry and combinators provide managed execution with default async
handling. `std.task.run(scheduler => { ... }, implementation = DefaultScheduler)`
creates an explicit owned scope with the selected implementation. The default
value belongs to std; callers need not import it for the one-argument form.
The callback's `scheduler` is a fresh running `SchedulerHandle`, not that
reusable implementation value. `std.task.start` is permitted only in a
managed scope; it is not unrestricted process/thread creation. Tasks inherit
the active handler environment, trace specs, runtime policy, limits, cancellation
scope, and trace links at their start site. Owner/lifetime requirements must
survive helper calls and package interfaces.

Combinators inside a run inherit its selected policy while retaining their own
child-group lifetime and cancellation boundaries. An explicit nested `run`
selects its own implementation; omitting its argument selects the std default,
not an ambient mutable global. The root managed execution uses that default
when there is no explicit selection. The behavioral `Scheduler` spec, default
value, and protected execution contract are specified in
[Scheduler Spec And Default Value](19-standard-library.md#24-scheduler-spec-and-default-value).

Agent instances own isolated state, not execution queues. Methods run in the
calling task; only explicit task operations or opt-in `Autonomous` startup add
concurrency. Scope exit settles active calls/owned tasks before releasing state.
Reference copies neither reparent instances nor create independent update rights.
See [Agent Ownership](03-agents-tools-prompts-memory.md#15-ownership-budgets-and-supervision).

## 3. Standard Combinators

`std.task` exports six combinators, also available through the prelude.
Each schedules closures under a shared budget. Its optional `limits` parameter
follows [Limits And Budgets](#9-limits-and-budgets).

```etas
public enum TaskError {
    EmptyRace,
    InvalidConcurrency,
    InvalidLimit,
}
```

| `std.task` API | Result / Escaping Row | Completion Contract |
|---|---|---|
| `join<T, effect E>(jobs: Array<() -> T ![E]>, limits: Array<Limit> = [])` | `Array<T> ![E, Error<TaskError>, Error<BudgetExceeded>]` | Input-ordered results; first unhandled failure initiates sibling cancellation. |
| `try_join<T, X, effect E>(jobs: Array<() -> T ![E, Error<X>]>, limits: Array<Limit> = [])` | `Result<Array<T>, X> ![E, Error<TaskError>, Error<BudgetExceeded>]` | Same fail-fast scheduling, but capture the common `Error<X>`. |
| `collect<T, X, effect E>(jobs: Array<() -> T ![E, Error<X>]>, limits: Array<Limit> = [])` | `Array<Result<T, X>> ![E, Error<TaskError>, Error<BudgetExceeded>]` | Wait for every branch; capture each selected `Error<X>`; input-ordered output. |
| `race<T, effect E>(jobs: Array<() -> T ![E]>, limits: Array<Limit> = [])` | `T ![E, Error<TaskError>, Error<BudgetExceeded>]` | First success; cancel/clean up losers. If all fail recoverably, propagate the primary original typed error. |
| `map_concurrent<A, B, effect E>(values: Array<A>, f: A -> B ![E], limits: Array<Limit> = [])` | `Array<B> ![E, Error<TaskError>, Error<BudgetExceeded>]` | Bounded fan-out, input-ordered results, fail-fast errors. |
| `map_concurrent_collect<A, B, X, effect E>(values: Array<A>, f: A -> B ![E, Error<X>], limits: Array<Limit> = [])` | `Array<Result<B, X>> ![E, Error<TaskError>, Error<BudgetExceeded>]` | Bounded fan-out, one result per input; selected typed errors do not cancel other items. |

| Parameter / Boundary | Rule |
|---|---|
| Empty array | After validating limits, `join`, `collect` and mapping return `[]`. `try_join` returns `Ok([])`. `race` raises `Error<TaskError>::raise(TaskError::EmptyRace)`. |
| Error type `X` | Select one concrete family from context, annotation or unique inference. Factor `Error<X>` out of the branch row. Ambiguity requires an explicit choice or error mapping. |
| Scheduling | Install the group's failure policy before starting children. Invoke each admitted job once without automatic retry or resampling. |
| Completion | Array results follow input order. [Section 10](#10-error-and-cancellation-semantics) governs primary failure selection, cancellation and cleanup before returning. |

Fixed heterogeneous tuples are also accepted by `join`, `try_join` and
`collect`. This is a compiler-known tuple signature scheme, not new variadic
generic syntax. For branches `job_i: () -> T_i ![E_i]`:

| Tuple Operation | Output Shape |
|---|---|
| `join((job_1, ..., job_n))` | `(T_1, ..., T_n)`; union of branch rows plus `Error<TaskError>` and `Error<BudgetExceeded>`. |
| `try_join((job_1, ..., job_n))` | `Result<(T_1, ..., T_n), X>`; one selected common error family, as above. |
| `collect((job_1, ..., job_n))` | `(Result<T_1, X>, ..., Result<T_n, X>)`; capture the same selected error family in every branch. |
| Empty tuple | Corresponding `()`, `Ok(())`, `()` after option validation. |
| `race` / mapping | Homogeneous array surface only; adapt heterogeneous values into an ordinary enum explicitly. |

```etas
let reports = std.task.map_concurrent(
    papers,
    paper => paper ~> PaperSummarizer,
    limits = [Concurrency(8), Tokens(120_000)]
);

let (profile, history) = std.task.join((
    () => LoadProfile(user),
    () => LoadHistory(user),
));
```

## 4. Type And Effect Rules

For arrays, tuples and mapping, union the residual callback rows after
handling and any explicit capture of `Error<X>`. Then add the combinator's
own `Error<TaskError>` and `Error<BudgetExceeded>`. Even when `X` is one
of these types, capture covers only failures delivered by children.
The ordinary single-error rule for `?` still applies.

`std.task.start(job)` contributes the job's effects, requests, captures,
trace behavior and determinism immediately. `Task<T, E>` preserves the result,
row and owner relationship. Dropping a handle cannot detach work or erase its
summary. Handling `Async` leaves unrelated child behavior visible. An empty
escaping row alone proves neither determinism nor absence of external requests.

## 5. Effect-Free Concurrency

Independent deterministic calls such as `normalize(left)` and `normalize(right)`
may overlap only when doing so preserves observations, value semantics,
capture and resource access, limits and failure outcomes. Agent methods
also require the instance checks in [section 11.7](#117-agent-instance-access).

## 6. Data Dependencies

Preserve producer-consumer order even for pure calls. In `analyze(parse(input))`,
`analyze` needs the result of `parse` before it can run.

## 7. Effect And Resource Conflicts

Concurrency checks include external resources and instance access. These are
necessary conditions, not a general proof that observations commute.

| Branch A | Branch B | Default judgment |
|---|---|---|
| `Memory::read<R>` | `Memory::read<R>` | Safe |
| `Memory::read<R>` | `Memory::write<R>` | Conflict |
| `Memory::write<R>` | `Memory::write<R>` | Conflict |
| `Memory::write<ProjectA>` | `Memory::write<ProjectB>` | Safe when regions are distinct |
| `ProjectWorkspace::write<"a.md">` | `ProjectWorkspace::write<"b.md">` | Safe when paths are proven disjoint |
| `ProjectWorkspace::write<_>` | `ProjectWorkspace::write<_>` | Runtime check or serialize when disjointness is unknown |
| `AcademicSearch::search` | `AcademicSearch::search` | Safe, but shared budgets apply |
| `CompanyEmail::send<WorkAccount>` | `StripePayment::charge<Account>` | Policy-sensitive |
| Agent read | Same-instance read | Shared reads allowed; transitive effects still checked |
| Agent write | Same-instance read/write | Overlap rejected, never queued |
| Agent access | Distinct-instance access | Local state disjoint; external resources/handlers/budgets may still conflict |

Track action/resource parameters and instance identity/access mode, not only
coarse tags. Store version checks require conditional operations such as
`put_versioned`; ordinary unconditional writes are not lost-update protection.
Shared services use explicit storage, [scoped channels](#118-scoped-message-channels)
or other library protocols. An agent has no implicit message queue.

## 8. Policy Happens-Before

Policies can impose ordering constraints. For example:

```etas
spec SafeEmail: trace =
    Approval::request >> CompanyEmail::send<WorkAccount>;
```

This concurrent expression is invalid:

```etas
join((
    () => approve("Send email?", draft),
    () => perform CompanyEmail::send(WorkAccount, draft),
));
```

The implicit permissions in `>>` do not establish ordering. The `join` scope
does not establish that matching accepted approval happens before sending.
Correct code must express the order:

```etas
let ok = approve("Send email?", draft);
if ok {
    perform CompanyEmail::send(WorkAccount, draft);
}
```

Concurrency analysis therefore reasons over a partial order of actions, not only
over a set of effects.

## 9. Limits And Budgets

Every combinator accepts `limits: Array<Limit> = []`. The empty array
inherits the enclosing constraints. A nonempty array adds local bounds.
Admission and charging must enforce all applicable bounds together.

```etas
let result = join((
    () => topic ~> Researcher,
    () => topic ~> CompetitorResearcher,
), limits = [
    Concurrency(2),
    Tokens(50_000),
    Cost(std.runtime.budget.usd(2.00)),
    WallTime(std.time.Duration::from_millis(30_000)),
]);
```

Validate limits before admitting work or handling empty input. Reject invalid
constants statically. For dynamic or decoded bounds, raise `Error<TaskError>`
for the first invalid entry in array order. `TaskError::InvalidConcurrency`
covers zero or an implementation ceiling violation. `TaskError::InvalidLimit`
covers other invalid values and inapplicable dimensions such as the loop-only
`Iterations`. Validation failures are recoverable and start no children.

| Bound | Enforcement |
|---|---|
| `Concurrency(n)` | Positive `usize`. Queue pending work before starting it. Active descendants count against every enclosing cap. Parked tasks, including parents awaiting children, release their slots and must reacquire them to run. |
| `Tokens`, `Cost` | Charge aggregate consumption to the group and each applicable ancestor. Reserve or check usage atomically across siblings. |
| `ContextTokens` | Apply the strictest active window bound to each model call. |
| `WallTime` | Apply the earliest deadline to all branches, including time spent waiting. |
| `Attempts` | Enforce the shared bound on retry or agent attempts. Admitting a task alone consumes no attempt. |

Duplicate dimensions use the stricter bound. Exhaustion stops admission,
cancels unfinished work and completes bounded cleanup in the owning scope.
Only then does the surviving enclosing computation receive
`Error<BudgetExceeded>`. A handler inside the exhausted scope cannot
prevent shutdown. See [limit outcomes](04-flows-human-gates-and-protocols.md#14-resource-contracts-and-budgeted-loops).

## 10. Error And Cancellation Semantics

Handlers may recover inside a child. Apply the group policy to failures
reaching the child boundary. A fail-fast decision stops new admissions and
cancels unfinished siblings. All policies wait for owned work and bounded
cleanup before delivering an outcome.

| Scope | Handling recoverable failures |
|---|---|
| Managed entry, `run`, `join`, `map_concurrent` | Fail fast and propagate the original primary error. |
| `try_join` | Fail fast. Return `Err(primary)` for the selected family `X`. Propagate any unhandled family outside `X` in preference to a captured result. |
| `collect`, `map_concurrent_collect` | Record each `Error<X>` as that item's `Err` and continue. Other unhandled families fail fast. |
| `race` | Defer recoverable failures while success remains possible. On first success stop admission and cancel losers. Break same-turn success ties by lowest input index. If all fail, propagate the original primary error. |

Drain ready terminal notifications in task-id order within a dispatch turn.
Among eligible failures that reach terminal state before cancellation settles,
choose the lowest input index or tuple position. For directly started children
use start order. Trace the primary and secondary failures. Cancellation itself
cannot replace the primary failure.

A surviving group can capture `Error<BudgetExceeded>` from a child's own
exhausted bound when `X` selects that family. Cancellation, hard faults and
shutdown of the group itself never become per-item results or race failures
that another success can override.

Observe cooperative cancellation at model and tool calls, effect actions,
memory operations, waits and loop boundaries. CPU-bound work may also use
implementation-defined safe points. Trace cancellation affecting
nondeterministic work or external actions.

`DefaultScheduler` uses a FIFO ready queue. Starting, yielding, or waking
appends a task to the queue, and each dispatch runs one cooperative quantum.
A yielding task cannot starve older ready work. External host completion timing
remains nondeterministic and is captured by the structured trace for replay.

Completion, resumption, cancellation, and scope exit coordinate task and
continuation state atomically. Each task has one terminal completion, and each
captured continuation has one terminal resumption or disposal. A task may wait
many times, capturing a fresh continuation at each suspension. A completion
racing cancellation cannot resume the same continuation twice or revive a
cancelled scope. Late completions are reconciled or discarded with trace
evidence. Completed external actions survive cancellation and may require
reconciliation.

On cooperative failure, cancellation or `finish`, unwind affected frames and
run [registered cleanup](19-standard-library.md#141-scope-and-cleanup)
before releasing ownership. Preserve the primary outcome and trace secondary
cleanup failures. Catching a local error cannot clear parent cancellation or
reset budgets. Forced process termination may prevent cleanup.

## 11. Handlers In Concurrent Scopes

Handlers are scoped dynamically. A handler around a concurrent expression applies
to all child branches in that scope:

```etas
handle {
    join((
        () => SaveDraft(a),
        () => SaveDraft(b),
    ))
} with DryRunWorkspace;
```

Use [layered effect transfer](06-effect-system-and-inference.md#24-handler-composition)
for composed handlers; child tasks inherit the same layer order and delimiters,
subject to capture checks. Handled requests/decisions remain in the trace.

Field/parameter `@inject` uses the executing task's scoped handlers, not a registry.
Concurrent resolutions remain independent and retain capture/cancellation/owner
checks. Providers may suspend only where permitted; shared agent references
retain aliases and owners, never grants or independent update rights.

### 11.1 Handler-Based Scheduling

The standard `std.task.Async` effect has `yield() -> unit` and
`await<T, effect E>(task: Task<T, E>) -> T` actions. `yield` keeps the current
task runnable; `await` waits for a particular task result. Both have default
handlers in managed execution. Their public contracts are specified in
[Task And Scheduling APIs](19-standard-library.md#2-task-and-scheduling-apis).

A scheduler author may bind the current continuation with `as k`:

```etas
Async::yield() as k => {
    scheduler.requeue(k, ());
}

Async::await(task) as k => {
    scheduler.park(task, k);
}
```

`as k` is not arbitrary continuation capture. Its type retains the action result,
handled answer, residual effects and owner; `never` actions cannot bind it.
Explicit/implicit immediate resumption and deferred transfer consume the same
single-shot handle.

### 11.2 Ownership And Transfer

Continuations are affine, scope-bound handles, not ordinary copyable values.
Passing one to an owner-preserving helper or scheduler queue consumes/transfers
ownership. They cannot be cloned, stored globally or persistently, returned
beyond their owner, sent to a model, or placed in a copying container. Closures
and aggregates cannot hide an escape or copy. A scheduler may hold them only
while their task and captured handler environment remain live. Runtime checks
also reject stale, wrong-owner, or already-consumed handles before resumption.

The ownership transitions are conceptually:

```text
arm-owned -> scheduler-owned (ready or waiting) -> resumed or cancelled
arm-owned -> immediate resume or unwound by finish/termination
```

Transfer changes the owner; it does not clone the continuation. Resumption may
later reach another `perform`, which captures a different one-shot handle.

`scheduler.requeue(k, value)` and `scheduler.park(task, k)` return `never` to the
current arm. A successful transfer stops that arm and gives control to the
scheduler; it does not abort the program. It cannot be followed by `resume`,
another transfer, or ordinary work on the consumed handle. All reachable arm
paths must still resume, finish, transfer, or take another non-returning path.
A plain enqueue returning `unit` does not satisfy that control-flow rule.

Controlled transfer may cross a child-task boundary inside the same owned
structured group. It always restores the original task's identity, frames,
handler environment, and constraints, rather than executing the continuation
as the scheduler or as another task. Arbitrary cross-thread transfer and
detachment are not source-language facilities. The owner cannot return while
an accepted continuation is still live: it must resume or cancel and unwind it.

### 11.3 Waiting And Wakeup

`std.task.start(job)` schedules work without waiting for its result. Starting
two jobs and then awaiting the first allows both to make progress; starting
and awaiting one before starting the other does not express that concurrency.

`park` requires the continuation of the matching `Async::await(task)` request,
with the task result type and owner preserved. It handles an already-completed
task without entering an indefinite wait. Completion registration and terminal
state observation must be atomic enough to prevent lost wakeups. Pending
waiters become runnable only on completion or a failure/cancellation decision;
they must not be busy-polled by repeatedly yielding.

Waiting suspends the current task, not the whole scheduler thread. Models,
streams, and other host operations need non-blocking adapters or managed
blocking offload. Yielding cannot turn a blocking host function into async I/O.
The standard handler adapter transfers work to the scope's selected policy.
`DefaultScheduler` chooses FIFO ready order; a custom `Scheduler` implementation
can choose another order without replacing wait-registration or result checks.
A custom handler can also change control behavior through the protected
transfer APIs, not the validity of task results or authorization of host work.

### 11.4 Handler Lifetime And Early Finish

Resuming a task reinstalls the captured handler environment (deep resumption).
Handler arms themselves follow ordinary enclosing-handler lookup rules. A
handler frame cannot disappear while inherited child work or a parked
continuation still depends on it. Normal managed scope exit settles that work
before committing the answer; task handles cannot escape a shorter-lived
handler environment they still depend on.

Each action invocation has its own arm/continuation. Arms may interleave;
there is no implicit global lock held across an arm's wait. Same-task lambda
and Handler captures preserve their mutable lexical bindings. A callable
retaining a local `var` is task-local, including when stored in another
callable or value container. Child-task inheritance and concurrent invocation
must enforce that ownership. Independent task input can capture an immutable
snapshot. Shared resources use explicit APIs and effect/resource conflict
checks. The full capture rules are in
[Lambda And Handler Capture](20-lexical-capture.md).

`finish value;` targets its enclosing handled expression, not whichever child
happens to be executing the arm. If that expression encloses a concurrent
scope, finishing it cancels and cleans up the unfinished child work it owns
before delivering its answer. A handler local to one child finishes only that
child's handled region. Competing finish/error/cancellation decisions cannot
complete the same region twice. No explicit continuation can resume a region
after it has finished.

### 11.5 Context And Analysis Preservation

Parking, requeueing, and wakeup retain task/parent scope ids, handler frames,
trace-spec state, current authorization checks, cancellation, remaining budgets,
and source/code-revision identity. They neither grant new authority nor restore
revoked permission from an old snapshot. Waiting time counts toward active
wall-time limits, and restarting a scheduler or creating a child cannot reset
parent budgets.

`Async` is scheduling control, not another external-authority root. Handling
its actions does not hide model/network/file requests, child errors, or trace
ordering. Standard task operations are compiler-recognized contracts: type and
effect analysis must follow the jobs they start, even through helper flows and
package interfaces. The usual union of effects is still insufficient for
approval happens-before; task dependencies and action order remain necessary.
No unrestricted multi-shot continuation or general shared-reference system is
introduced by this extension.

### 11.6 Complete Example

This design example uses the standard task protocol and optional `as k`. It is
not a claim that the current interpreter implements these APIs. The two jobs
are started before either is awaited. It explicitly selects a custom ready
policy and writes the handler adapter; business code normally omits both and
uses the standard default.

```etas
import std.task;
import std.task.Async;
import std.task.scheduler.{Scheduler, ReadyTask};

type NewestFirst = {};

impl NewestFirst ~ Scheduler {
    flow select(var self, ready: Array<ReadyTask>) -> usize ![] {
        // The scheduler contract supplies a non-empty snapshot.
        return ready.len() - 1;
    }
}

@model("configured-model")
agent Reviewer = {};
impl Reviewer {
    public flow run(self, request: string) -> string {
        perform Async::yield();

        let prompt = Prompt::new()
            .system(Trusted("Review the request and report concrete issues."))
            .data(request);

        return perform infer(prompt);
    }
}

flow main(args: Array<string>) -> i32 {
    return std.task.run(scheduler => {
        handle {
            let correctness = std.task.start(
                () => (Reviewer {}).run("Check correctness")
            );
            let security = std.task.start(
                () => (Reviewer {}).run("Check security")
            );

            let a = std.task.await(correctness);
            let b = std.task.await(security);

            std.io.println(std.text.join([a, b], "\n"));
            0
        } with {
            Async::yield() as k => {
                scheduler.requeue(k, ());
            }

            Async::await(task) as k => {
                scheduler.park(task, k);
            }
        }
    }, NewestFirst {});
}
```

The unit value queued by `requeue` matches `Async::yield`'s result type. `park`
preserves the relationship between a task result and the captured await
continuation. Failure is propagated by the task protocol, not passed to that
continuation as a fake string. Unhandled task or output errors fail execution
instead of returning the normal exit code `0`; application-specific recovery
can use ordinary outer handlers. The example does not add an aborting `?` or
change the existing Error-to-Result semantics.

Omitting `NewestFirst {}` uses `DefaultScheduler` without an extra import.
Omitting the explicit `handle ... with ...` layer uses the standard handler
adapter automatically. Ready-order selection is independent of that adapter;
neither choice grants authority or permits a task/continuation to escape.

### 11.7 Agent Instance Access

[Agent Semantics](03-agents-tools-prompts-memory.md#13-operational-intuition)
defines shared reads, exclusive updates across suspension, helper calls,
commit/unwind and alias guards. Concurrency adds these obligations:

| Boundary | Contract |
|---|---|
| Source order | Ordinary calls remain sequential unless a transformation proves equivalence; no implicit future. |
| Child work | Check instance-use summaries at `start`/combinator entry over overlapping task lifetimes. `await`/`join` establishes completion for later reuse; possible scheduler serialization is not proof. Receiver access starts at the actual call, not task creation. |
| Identity | Bound methods, roles, imports, injected values and containers preserve aliases/access modes; copied references are not distinct instances. |
| Context | Inherit caller restrictions, accounts, cancellation and handlers. Child tasks check capture affinity; a same-task agent call is not a capture boundary. |
| Scheduling | Suspension releases a runnable slot, not receiver access or budget obligations. Scheduler ready queues remain; per-agent queues do not. |
| Task waits | Reject proven unavoidable wait cycles; concrete closed cycles fail the affected structured execution. |

### 11.8 Scoped message channels

`std.task.run` and the structured task combinators install a
`std.task.channel.ChannelOps` Handler for their scope.
`Channel::bounded<T>(capacity)` creates one FIFO with a positive message capacity
and returns `Result<(Sender<T>, Receiver<T>), ChannelError>`. Zero capacity
returns `InvalidCapacity`. Copies of an endpoint refer to the same queue.
The scope owns the endpoints and releases the retained messages when it settles.

| Operation | Delivery and completion |
|---|---|
| `sender.send(value)` | Enqueue once, waiting for a slot when full. Closing returns `SendError::Closed(value)`. |
| `sender.try_send(value)` | Enqueue immediately or return the original value in `Full(value)` or `Closed(value)`. |
| `receiver.recv()` | Wait for one message. Return `Ok(Some(value))` on delivery and `Ok(None)` when closed and drained. A second receiver sees `Busy` while the first holds the receive reservation. |
| `receiver.try_recv()` | Return one message or `Empty`, `Closed`, or `Busy`. |
| `sender.close()`, `receiver.close()` | Close both endpoints, wake blocked tasks and preserve accepted messages for draining. Repeated close succeeds. |

For example, a UI scope can start a background producer and wait for its result.

```etas
let result = std.task.run((scope: std.task.Scheduler) => {
    let (tx, rx) = Channel::bounded<string>(1).unwrap();
    let producer = std.task.start(() => {
        tx.send("approval complete").unwrap();
        tx.close();
        return ();
    });
    let event = rx.recv().unwrap();
    std.task.await(producer);
    return event;
});
```

Import `std.task.channel.Channel` for this example. A session router can handle
a producer’s destination request and resume it with that session’s sender. The
producer then calls `send`, so backpressure suspends the producer and the UI
can drain the queue. A terminal reader can forward keyboard and mouse input
to the same endpoint.

The channel Handler supplies the scope on creation. On an endpoint action it
can resume with `Decision::Use` to route the operation, or `Decision::Ready` to
supply its result. The requesting task executes the routed operation after
resumption. Waiting releases its scheduler slot. The scheduler checks the
observed queue revision and registers the waiter together. Cancelling a parked
task releases its registration. A completed enqueue or dequeue remains committed.

The live scheduler snapshot reports the channel ID, owner, capacity, occupancy,
closed state and waiters. Checkpoints retain the FIFO and wait registrations
along with the task machines, so execution can continue from the same state.

## 12. Trace And Replay

Concurrent traces retain task/scope identity, scheduler selection and decisions,
action/handler events, continuation transfers, wakeup winners, budget usage and
cancellation/failure outcomes. Replay preserves the recorded logical ordering;
it need not reproduce wall-clock timing.
Agent events retain instance/call/parent-call identity, access decisions, state
versions and commit/abort outcomes. No mailbox order exists to replay, but model
outputs, external observations and consequential task ordering still do.

`Task`, `SchedulerHandle` and continuation handles cannot be serialized,
hashed, compared, persisted or supplied to models/hosts as ordinary values.
Checkpoint restoration must preserve their scope/ownership and single-shot
state, not expose them through source-level decoding. Reusable values satisfying
`Scheduler` are distinct from live handles.

Any scheduling transformation must preserve dependencies, action ordering,
handler behavior, limits and replay obligations. Missing proof does not permit
reordering observable effects.
