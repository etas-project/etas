module app;
import std.command.Command;
import std.task.Scheduler;
import std.io.IOError;

type Project = unit;
impl Project ~ std.fs.Region {}

flow run_one(command: Command) -> string {
    return handle {
        let result = std.command.run(command);
        std.codec.text.utf8_decode(result.stdout, std.codec.text.Strict).unwrap()
    } with {
        Error<IOError>::raise(IOError::PermissionDenied) => finish "denied";
    };
}

flow main(args: Array<string>) -> i32 {
    let root = std.fs.root<Project>();
    let first = Command::new("/usr/bin/printf", ["one"]).with_cwd(root);
    let second = Command::new("/usr/bin/printf", ["two"]).with_cwd(root);
    let changed = Command::new("/usr/bin/printf", ["changed"]).with_cwd(root);
    let done = std.task.run((scheduler: Scheduler) => {
        if !std.command.review([first, second]) { return false; }
        let values = std.task.map_concurrent([second, first], run_one);
        std.io.println(std.text.join(values, ","));
        std.io.println(run_one(changed));
        std.io.println(run_one(first));
        return true;
    });
    if !done { std.io.println("batch denied"); }
    return 0;
}
