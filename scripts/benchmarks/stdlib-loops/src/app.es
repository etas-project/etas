module app;
import std.runtime.time.{monotonic, elapsed};
import std.random.Rng;

public flow main(args: Array<string>) -> i32 {
    var n: usize = 0;
    var total: u128 = 0;
    let width_start = monotonic();
    while n < 256 {
        total = total + usize::width().bits;
        n = n + 1;
    }
    let width_ms = elapsed(width_start).as_millis().bits;
    let count_start = monotonic();
    n = 0;
    while n < 256 {
        total = total + std.math.count_ones<u128>(18446744073709551360 + n.bits).bits;
        n = n + 1;
    }
    let count_ms = elapsed(count_start).as_millis().bits;
    let random_start = monotonic();
    var rng = Rng::new(42);
    var last: u64 = 0;
    n = 0;
    while n < 64 {
        let (next, word) = rng.next_u64();
        rng = next;
        last = word;
        n = n + 1;
    }
    let random_ms = elapsed(random_start).as_millis().bits;
    let data = std.text.repeat("abcd1234", 8).utf8;
    let sha_start = monotonic();
    let sha = std.crypto.sha256(data);
    let sha_ms = elapsed(sha_start).as_millis().bits;
    std.io.println(std.text.from_u128(width_ms));
    std.io.println(std.text.from_u128(count_ms));
    std.io.println(std.text.from_u128(random_ms));
    std.io.println(std.text.from_u128(sha_ms));
    std.io.println(std.text.from_u128(total));
    std.io.println(std.text.from_u128(last.bits));
    std.io.println(std.runtime.value.Data::Bytes(sha).tagged(1024).unwrap());
    return 0;
}
