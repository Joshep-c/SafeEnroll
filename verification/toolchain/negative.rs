use vstd::prelude::*;
verus! {
proof fn verus_rejects_invalid_arithmetic()
{
    assert(1int == 2int);
}
}
fn main() {}
