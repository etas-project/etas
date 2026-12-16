module app;
import std.runtime.time.{monotonic, elapsed};
import std.collections.BitSet;

public flow main(args: Array<string>) -> i32 {
    let input = "StraßeΣİﬃ";
    let first_start = monotonic();
    let first = std.text.unicode.casefold(input);
    let first_ms = elapsed(first_start).as_millis().bits;

    var folded = "";
    var n: usize = 0;
    let repeat_start = monotonic();
    while n < 8 {
        folded = std.text.unicode.casefold(input);
        n = n + 1;
    }
    let repeat_ms = elapsed(repeat_start).as_millis().bits;

    let bits = BitSet::new(256).complement();
    var total: usize = 0;
    n = 0;
    let count_start = monotonic();
    while n < 32 {
        total = total + bits.count();
        n = n + 1;
    }
    let count_ms = elapsed(count_start).as_millis().bits;
    std.io.println(std.text.from_u128(first_ms));
    std.io.println(std.text.from_u128(repeat_ms));
    std.io.println(std.text.from_u128(count_ms));
    std.io.println(first);
    std.io.println(folded);
    std.io.println(std.text.from_usize(total));
    return 0;
}
