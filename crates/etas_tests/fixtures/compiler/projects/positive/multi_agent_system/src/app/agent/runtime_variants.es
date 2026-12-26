module app.agent.runtime_variants;

import std.agent.prompt.Prompt;
import std.json.JsonValue;
import std.runtime.limits.Tokens;
import std.core.{abort};
import std.io.{println};
import std.memory.{StorageError, Store, version};
import std.runtime.{checkpoint};
import std.task.{run, Scheduler};

public type RuntimeTask = {
    topic: string,
    draft: string,
};

public type RuntimeReviewInput = {
    topic: string,
    plan: string,
    evidence: string,
};

public type RuntimeEvidence = {
    evidence: string,
};

public type RuntimeReview = {
    summary: string,
    score: i32,
};

type RuntimeMemorySchema = {
    Drafts: Store<string, string>,
    Evidence: Store<string, string>,
    Reviews: Store<string, RuntimeReview>,
};

let RuntimeMemory =
    std.memory.region<RuntimeMemorySchema>(
        stable_id = "multi_agent_system_runtime_variants",
        store = "multi-agent-system-runtime-variants"
    );

public tool EvidenceLookup(input: RuntimeTask) -> string {
    return "local evidence for " + input.topic;
}

@limits([Tokens(96)])
public agent Planner = {};

impl Planner {
    public flow run(self, input: RuntimeTask) -> string {
        return perform infer(Prompt::new()
            .system(Trusted("Return a concise plan for the task."))
            .data(JsonValue::Object({
                "topic" => JsonValue::String(input.topic),
                "draft" => JsonValue::String(input.draft),
            })));
    }
}

@tools([EvidenceLookup], choice = "required")
@limits([Tokens(256)])
public agent Researcher = {};

impl Researcher {
    public flow run(self, input: RuntimeTask) -> RuntimeEvidence {
        return perform infer(Prompt::new()
            .system(Trusted("Your first assistant response must be an EvidenceLookup tool call, not text. EvidenceLookup arguments must be a JSON object with topic:string and draft:string copied from input. After the tool result is returned, answer with JSON containing evidence:string."))
            .data(JsonValue::Object({
                "topic" => JsonValue::String(input.topic),
                "draft" => JsonValue::String(input.draft),
            })));
    }
}

@limits([Tokens(128)])
public agent Reviewer = {};

impl Reviewer {
    public flow run(self, input: RuntimeReviewInput) -> RuntimeReview {
        return perform infer(Prompt::new()
            .system(Trusted("Return JSON with summary:string and score:i32."))
            .data(JsonValue::Object({
                "topic" => JsonValue::String(input.topic),
                "plan" => JsonValue::String(input.plan),
                "evidence" => JsonValue::String(input.evidence),
            })));
    }
}

public flow runtime_task(topic: string, draft: string) -> RuntimeTask {
    return RuntimeTask {
        topic = topic,
        draft = draft,
    };
}

public flow runtime_review_input(
    topic: string,
    plan: string,
    evidence: string,
) -> RuntimeReviewInput {
    return RuntimeReviewInput {
        topic = topic,
        plan = plan,
        evidence = evidence,
    };
}

public flow fallback_review(topic: string) -> RuntimeReview {
    return RuntimeReview {
        summary = "fallback review for " + topic,
        score = 1,
    };
}

public flow run_three_agent_version(task: RuntimeTask) -> RuntimeReview
    ![Error<IOError>, Memory]
{
    let review = run((scheduler: Scheduler) => {
        let plan = Planner {}.run(task);
        let evidence = Researcher {}.run(task);
        return Reviewer {}.run(runtime_review_input(task.topic, plan, evidence.evidence));
    });
    println(review.summary);
    return review;
}

public flow run_retry_checkpoint_version(task: RuntimeTask) -> RuntimeReview
    ![Error<IOError>, Memory]
{
    checkpoint("multi-agent-retry-start");
    let review = run((scheduler: Scheduler) => {
        var plan = "";
        retry {
            plan = Planner {}.run(task);
        }
        let evidence = Researcher {}.run(task);
        return Reviewer {}.run(runtime_review_input(task.topic, plan, evidence.evidence));
    });
    checkpoint("multi-agent-retry-end");
    println(review.summary);
    return review;
}

public flow run_memory_conflict_version(task: RuntimeTask) -> RuntimeReview
    ![Error<IOError>, Error<StorageError>, Memory]
{
    RuntimeMemory.Drafts.put(task.topic, task.draft);
    let review = run_three_agent_version(task);
    RuntimeMemory.Reviews.upsert(task.topic, review);
    let handled = handle {
        let stale = version("mv1:0000000000000000000000000000000000000000000000000000000000000000:00000000000000000000000000000000:0000000000000001");
        RuntimeMemory.Reviews.put_versioned(task.topic, review, stale);
        review
    } with {
        Error<StorageError>::raise(error) => {
            if error.code == "condition_conflict" {
                finish fallback_review(task.topic);
            }
            perform Error::raise<StorageError>(error);
        }
    };
    RuntimeMemory.Reviews.upsert(task.topic, handled);
    return handled;
}

public flow run_cached_review_version(task: RuntimeTask) -> RuntimeReview
    ![Error<IOError>, Error<StorageError>, Memory]
{
    RuntimeMemory.Drafts.upsert(task.topic, task.draft);
    let review = run_retry_checkpoint_version(task);
    RuntimeMemory.Evidence.upsert(task.topic, "cached evidence");
    RuntimeMemory.Reviews.upsert(task.topic, review);
    let cached = RuntimeMemory.Reviews.get(task.topic);
    checkpoint("multi-agent-cache-read");
    return cached.unwrap();
}

public flow run_abort_guard_version(task: RuntimeTask) -> RuntimeReview
    ![Error<IOError>, Error<StorageError>, Memory]
{
    if task.topic == "" {
        abort("runtime variant requires a topic");
    }
    let review = run_memory_conflict_version(task);
    if review.score < 0 {
        return fallback_review(task.topic);
    }
    return review;
}
