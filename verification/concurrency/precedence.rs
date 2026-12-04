use vstd::prelude::*;

verus! {

ghost struct PublishedCall {
    invocation: nat,
    publication: nat,
    response: Option<nat>,
}

spec fn inside_call(call: PublishedCall) -> bool {
    call.invocation <= call.publication
        && match call.response {
            Some(response) => call.publication <= response,
            None => true,
        }
}

spec fn finishes_before(first: PublishedCall, second: PublishedCall) -> bool {
    match first.response {
        Some(response) => response < second.invocation,
        None => false,
    }
}

// Indices express the order of the actual publications supplied by a client.
// A lost response is represented by None and adds no outgoing precedence edge.
proof fn publication_order_respects_precedence(calls: Seq<PublishedCall>)
    requires
        forall|i: int| 0 <= i < calls.len() ==> inside_call(#[trigger] calls[i]),
        forall|i: int, j: int| 0 <= i <= j < calls.len() ==>
            (#[trigger] calls[i]).publication <= (#[trigger] calls[j]).publication,
    ensures
        forall|i: int, j: int| 0 <= i < calls.len() && 0 <= j < calls.len()
            && finishes_before(#[trigger] calls[i], #[trigger] calls[j]) ==> i < j,
{
    assert forall|i: int, j: int| 0 <= i < calls.len() && 0 <= j < calls.len()
        && finishes_before(#[trigger] calls[i], #[trigger] calls[j]) implies i < j by {
        let first = calls[i];
        let second = calls[j];
        assert(inside_call(first) && inside_call(second));
        assert(first.response.is_some());
        assert(first.publication <= first.response.unwrap());
        assert(first.response.unwrap() < second.invocation);
        assert(second.invocation <= second.publication);
        if j <= i {
            assert(second.publication <= first.publication);
        }
    }
}

} // verus!

fn main() {}
