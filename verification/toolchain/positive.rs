use vstd::prelude::*;
verus! {
proof fn verus_accepts_valid_arithmetic(x: int)
    requires x >= 0,
{
    assert(x + 1 > x);
}
}
fn main() {}
