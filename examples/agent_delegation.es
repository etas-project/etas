module agent_delegation;

import std.io.println;

effect Consult {
    action ask(question: string) -> string;
}

tool consult(question: string) -> string ![Consult::ask, Agentic] {
    return perform Consult::ask(question);
}

@model("configured-model")
agent Expert = {};

impl Expert {
    public flow answer(self, question: string) -> string {
        return perform infer(question, system = Trusted("Give concise specialist advice."));
    }
}

@model("configured-model")
agent Assistant = {};

impl Assistant {
    @tools([consult])
    public flow answer(self, question: string) -> string {
        return perform infer(question, system = Trusted("Use consult when you need specialist advice, then answer the user."));
    }
}

flow Ask(question: string) -> string {
    let assistant = Assistant {};
    let expert = Expert {};
    return assistant.answer(question) with {
        Consult::ask(question) => expert.answer(question);
    };
}

flow live(args: Array<string>) -> i32 {
    println(Ask("Should a small service start with a monolith or microservices?"));
    return 0;
}

flow main(args: Array<string>) -> i32 {
    let question = "Should a small service start with a monolith or microservices?";
    // Exercise the same tool and routing offline; no model chooses the tool here.
    let expert = Expert {};
    let advice = (consult(question) with {
        Consult::ask(question) => expert.answer(question);
    }) with {
        Agentic::infer<Expert::answer, string>(_, _) => "Start with a modular monolith.";
    };
    println(advice);
    if advice != "Start with a modular monolith." { return 1; }
    return 0;
}
