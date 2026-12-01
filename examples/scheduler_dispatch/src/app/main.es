module app.main;
import std.task.scheduler.SchedulerHandle;
import std.runtime.time.now;
import std.io.println;
agent Counter = { count: usize };
impl Counter {
    flow bump(var self) -> unit { self.count = self.count + 1; }
    flow apply(var self, updates: usize) -> usize {
        var value = self.count;
        var index: usize = 0;
        while index < updates {
            value = value + 1;
            index = index + 1;
        }
        self.count = value;
        return value;
    }
}
public flow main(args: Array<string>) -> i32 {
    let counter = Counter { count = 0 };
    return std.task.run((scheduler: SchedulerHandle) => {
        var batch: usize = 0;
        while batch < 8 {
            batch = batch + 1;
            let start = now().unix_millis;
            var index: usize = 0;
            while index < 1000 { counter.bump(); index = index + 1; }
            println(std.text.from_i128(now().unix_millis - start));
        }
        return 0;
    });
}

public flow batched_updates(args: Array<string>) -> i32 {
    let counter = Counter { count = 0 };
    return std.task.run((scheduler: SchedulerHandle) => {
        var round: usize = 0;
        while round < 8 {
            let start = now().unix_millis;
            var turn: usize = 0;
            while turn < 100 {
                turn = turn + 1;
                let expected = (round * 100 + turn) * 1000;
                if counter.apply(1000) != expected { return 1; }
            }
            println(std.text.from_i128(now().unix_millis - start));
            round = round + 1;
        }
        return 0;
    });
}
