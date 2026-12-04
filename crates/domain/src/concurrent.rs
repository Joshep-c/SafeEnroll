use vstd::prelude::*;
use vstd::rwlock::{RwLock, RwLockPredicate};
use vstd::slice::slice_to_vec;

use crate::catalog::{bytes_eq, find_group};
#[cfg(verus_only)]
use crate::catalog::{group_index, group_index_unique, has_group};
use crate::{Catalog, Outcome, Record, Request, State, available, enroll};
#[cfg(verus_only)]
use crate::{admissions, availability, step};

verus! {

pub struct GroupAvailability {
    pub group: u32,
    pub capacity: u32,
    pub available: u32,
    pub enabled: bool,
}

pub struct EnrollmentSummary {
    pub student: Vec<u8>,
    pub group: u32,
    pub workshop_id: u32,
}

pub struct Snapshot {
    pub groups: Vec<GroupAvailability>,
    pub enrollments: Vec<EnrollmentSummary>,
    observed: Ghost<Seq<Record>>,
}

impl Snapshot {
    pub closed spec fn matches_observation(
        &self,
        catalog: &Catalog,
        student: Option<&[u8]>,
        group_ids: &[u32],
    ) -> bool {
        snapshot_matches(catalog, self.observed@, student_view(student), group_ids@, self)
    }
}

spec fn student_view(student: Option<&[u8]>) -> Option<Seq<u8>> {
    match student {
        Some(code) => Some(code@),
        None => None,
    }
}

spec fn group_projection(catalog: &Catalog, records: Seq<Record>, id: u32)
    -> Option<GroupAvailability>
{
    let groups = catalog.groups_spec();
    if has_group(groups, id) {
        let group = groups[group_index(groups, id)];
        Some(GroupAvailability {
            group: id,
            capacity: group.capacity,
            available: availability(catalog, records, id).unwrap(),
            enabled: group.enabled,
        })
    } else {
        None
    }
}

spec fn group_rows(catalog: &Catalog, records: Seq<Record>, ids: Seq<u32>)
    -> Seq<GroupAvailability>
    decreases ids.len(),
{
    if ids.len() == 0 {
        Seq::empty()
    } else {
        let prefix = group_rows(catalog, records, ids.drop_last());
        match group_projection(catalog, records, ids.last()) {
            Some(row) => prefix.push(row),
            None => prefix,
        }
    }
}

// Each snapshot row has a fresh owned copy of its student code. The specification
// compares the byte view of that copy with the code stored in the original record.
spec fn enrollment_rows(records: Seq<Record>, student: Option<Seq<u8>>)
    -> Seq<(Seq<u8>, u32, u32)>
    decreases records.len(),
{
    if records.len() == 0 {
        Seq::empty()
    } else {
        let record = records.last();
        let prior = enrollment_rows(records.drop_last(), student);
        let code = record.request.student_spec();
        match record.outcome {
            Outcome::Confirmed { group, workshop_id } if student.is_none() || student == Some(code) =>
                prior.push((code, group, workshop_id)),
            _ => prior,
        }
    }
}

spec fn row_view(row: &EnrollmentSummary) -> (Seq<u8>, u32, u32) {
    (row.student@, row.group, row.workshop_id)
}

spec fn snapshot_matches(
    catalog: &Catalog,
    records: Seq<Record>,
    student: Option<Seq<u8>>,
    ids: Seq<u32>,
    target: &Snapshot,
) -> bool {
    &&& target.groups@ == group_rows(catalog, records, ids)
    &&& target.enrollments@.map_values(|r: EnrollmentSummary| row_view(&r))
        == enrollment_rows(admissions(records), student)
}

ghost enum Operation {
    Enroll(Request, Outcome),
    Snapshot(Option<Seq<u8>>, Seq<u32>, Snapshot),
}

ghost struct Event {
    operation: Operation,
    before: Seq<Record>,
    after: Seq<Record>,
}

spec fn valid_event(catalog: &Catalog, event: Event) -> bool {
    match event.operation {
        Operation::Enroll(request, outcome) =>
            (event.after, outcome) == step(catalog, event.before, request),
        Operation::Snapshot(student, ids, snapshot) =>
            event.after == event.before
                && snapshot.observed@ == event.before
                && snapshot_matches(catalog, event.before, student, ids, &snapshot),
    }
}

spec fn valid_history(catalog: &Catalog, events: Seq<Event>, records: Seq<Record>) -> bool
    decreases events.len(),
{
    if events.len() == 0 {
        records.len() == 0
    } else {
        let last = events.last();
        &&& last.after == records
        &&& valid_event(catalog, last)
        &&& valid_history(catalog, events.drop_last(), last.before)
    }
}

proof fn append_event(catalog: &Catalog, events: Seq<Event>, event: Event)
    requires
        valid_history(catalog, events, event.before),
        valid_event(catalog, event),
    ensures
        valid_history(catalog, events.push(event), event.after),
{
    assert(events.push(event).drop_last() =~= events);
    assert(events.push(event).last() == event);
}

struct Ledger {
    state: State,
    history: Ghost<Seq<Event>>,
}

ghost struct StorePredicate {
    catalog: Catalog,
}

impl RwLockPredicate<Ledger> for StorePredicate {
    closed spec fn inv(self, ledger: Ledger) -> bool {
        ledger.state.invariant(&self.catalog)
            && valid_history(&self.catalog, ledger.history@, ledger.state.records_spec())
    }
}

pub struct EnrollmentStore {
    catalog: Catalog,
    ledger: RwLock<Ledger, StorePredicate>,
}

impl EnrollmentStore {
    #[verifier::type_invariant]
    spec fn well_formed(&self) -> bool {
        self.catalog.valid() && self.ledger.pred().catalog == self.catalog
    }

    pub closed spec fn catalog_model(&self) -> Catalog {
        self.catalog
    }

    pub fn new(catalog: Catalog) -> Self
        requires catalog.valid(),
    {
        let state = State::new(&catalog);
        let ledger = Ledger { state, history: Ghost(Seq::empty()) };
        let lock = RwLock::new(ledger, Ghost(StorePredicate { catalog }));
        Self { catalog, ledger: lock }
    }

    pub fn enroll(&self, request: Request) -> (outcome: Outcome)
        requires request.key_spec().len() > 0,
    {
        proof { use_type_invariant(self); }
        let (mut ledger, guard) = self.ledger.acquire_write();
        let ghost prior = ledger.history@;
        let ghost before = ledger.state.records_spec();
        let ghost input = request;
        let outcome = enroll(&self.catalog, &mut ledger.state, request);
        let ghost publication = Event {
            operation: Operation::Enroll(input, outcome),
            before,
            after: ledger.state.records_spec(),
        };
        proof { append_event(&self.catalog, prior, publication); }
        ledger.history = Ghost(prior.push(publication));
        assert(ledger.history@ == prior.push(publication));
        // release_write transfers this value and its history together.
        guard.release_write(ledger);
        outcome
    }

    pub fn snapshot(&self, student: Option<&[u8]>, group_ids: &[u32]) -> (snapshot: Snapshot)
        ensures snapshot.matches_observation(&self.catalog_model(), student, group_ids),
    {
        proof { use_type_invariant(self); }
        let (mut ledger, guard) = self.ledger.acquire_write();
        let ghost prior = ledger.history@;
        let snapshot = read_snapshot(&self.catalog, &ledger.state, student, group_ids);
        let ghost publication = Event {
            operation: Operation::Snapshot(student_view(student), group_ids@, snapshot),
            before: ledger.state.records_spec(),
            after: ledger.state.records_spec(),
        };
        proof { append_event(&self.catalog, prior, publication); }
        ledger.history = Ghost(prior.push(publication));
        assert(ledger.history@ == prior.push(publication));
        guard.release_write(ledger);
        snapshot
    }
}

fn read_snapshot(
    catalog: &Catalog,
    state: &State,
    student: Option<&[u8]>,
    group_ids: &[u32],
) -> (snapshot: Snapshot)
    requires state.invariant(catalog),
    ensures
        snapshot.observed@ == state.records_spec(),
        snapshot.matches_observation(catalog, student, group_ids),
{
    proof { catalog.spec_views(); }
    let mut groups = Vec::new();
    let mut index = 0;
    let ghost records = state.records_spec();
    assert(group_ids@.take(0) =~= Seq::<u32>::empty());
    while index < group_ids.len()
        invariant
            index <= group_ids@.len(),
            state.invariant(catalog),
            records == state.records_spec(),
            catalog.groups_spec() == catalog.groups@,
            crate::catalog::distinct_groups(catalog.groups@),
            groups@ == group_rows(catalog, records, group_ids@.take(index as int)),
        decreases group_ids@.len() - index,
    {
        let id = group_ids[index];
        let ghost prior = group_ids@.take(index as int);
        let ghost next = group_ids@.take(index as int + 1);
        assert(next.drop_last() =~= prior);
        assert(next.last() == id);
        if let Some(position) = find_group(catalog.groups.as_slice(), id) {
            proof { group_index_unique(catalog.groups@, id, position as int); }
            let item = &catalog.groups[position];
            let availability = available(catalog, state, id);
            assert(availability.is_some());
            let available_count = availability.unwrap();
            let row = GroupAvailability {
                group: id, capacity: item.capacity, available: available_count, enabled: item.enabled,
            };
            assert(group_projection(catalog, records, id) == Some(row));
            groups.push(row);
        } else {
            assert(group_projection(catalog, records, id).is_none());
        }
        index += 1;
    }
    assert(group_ids@.take(index as int) =~= group_ids@);

    let active = state.enrollments();
    let ghost admitted = state.admission_spec();
    let mut enrollments: Vec<EnrollmentSummary> = Vec::new();
    let mut index = 0;
    assert(admitted.take(0) =~= Seq::<Record>::empty());
    while index < active.len()
        invariant
            index <= active@.len() == admitted.len(),
            admitted == admissions(records),
            records == state.records_spec(),
            forall|i: int| 0 <= i < active@.len() ==> crate::enrollment_matches(
                &(#[trigger] active@[i]), &admitted[i],
            ),
            enrollments@.map_values(|r: EnrollmentSummary| row_view(&r))
                == enrollment_rows(admitted.take(index as int), student_view(student)),
        decreases active@.len() - index,
    {
        let item = &active[index];
        let ghost prior = admitted.take(index as int);
        let ghost next = admitted.take(index as int + 1);
        let ghost last = admitted[index as int];
        assert(next.drop_last() =~= prior);
        assert(next.last() == last);
        assert(crate::enrollment_matches(item, &last));
        let selected = match student {
            Some(code) => bytes_eq(item.student, code),
            None => true,
        };
        if selected {
            let row = EnrollmentSummary {
                student: slice_to_vec(item.student),
                group: item.group,
                workshop_id: item.workshop_id,
            };
            assert(row_view(&row) == (last.request.student_spec(), item.group, item.workshop_id));
            let ghost former = enrollments@;
            enrollments.push(row);
            assert(enrollments@.map_values(|r: EnrollmentSummary| row_view(&r)) =~=
                former.map_values(|r: EnrollmentSummary| row_view(&r)).push(row_view(&row)));
        }
        index += 1;
    }
    assert(admitted.take(index as int) =~= admitted);
    Snapshot { groups, enrollments, observed: Ghost(records) }
}

} // verus!
