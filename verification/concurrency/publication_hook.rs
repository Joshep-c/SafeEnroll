use vstd::atomic::{PAtomicU64, PermissionU64};
use vstd::invariant::{AtomicInvariant, InvariantPredicate};
use vstd::open_atomic_invariant;
use vstd::prelude::*;
#[cfg(rwlock_negative)]
use vstd::rwlock::{RwLockPredicate, WriteHandle};

verus! {

tracked struct Publication {
    tracked permission: PermissionU64,
    ghost history: Seq<u64>,
}

ghost struct Protocol;

impl InvariantPredicate<int, Publication> for Protocol {
    closed spec fn inv(atomic_id: int, data: Publication) -> bool {
        data.permission.id() == atomic_id
            && data.history.len() > 0
            && data.history.last() == data.permission.value()
    }
}

// The caller can retain the atomic permission and append the event in the
// very same atomic block as the publication.
fn publish_atomic(
    atomic: &PAtomicU64,
    value: u64,
    Tracked(inv): Tracked<&AtomicInvariant<int, Publication, Protocol>>,
) -> (history: Ghost<(Seq<u64>, Seq<u64>)>)
    requires inv.constant() == atomic.id(),
    ensures
        history@.0.len() > 0,
        history@.1 == history@.0.push(value),
    opens_invariants [inv.namespace()],
{
    let ghost history;
    open_atomic_invariant!(inv => publication => {
        atomic.store(Tracked(&mut publication.permission), value);
        proof {
            let previous = publication.history;
            let next = previous.push(value);
            publication.history = next;
            history = (previous, next);
        }
    });
    Ghost(history)
}

// Negative control compiled only on demand. The lock's publication is
// encapsulated inside release_write, which is not a primitive atomic call.
#[cfg(rwlock_negative)]
fn publish_rwlock<Pred: RwLockPredicate<u64>>(
    handle: WriteHandle<'_, u64, Pred>,
    value: u64,
    Tracked(inv): Tracked<&AtomicInvariant<int, Publication, Protocol>>,
)
    requires handle.rwlock().inv(value),
    opens_invariants [inv.namespace()],
{
    open_atomic_invariant!(inv => publication => {
        handle.release_write(value);
    });
}

} // verus!

fn main() {}
