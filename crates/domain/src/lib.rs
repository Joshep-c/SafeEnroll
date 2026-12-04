use vstd::prelude::*;

mod catalog;
pub mod concurrent;
#[cfg(verus_only)]
pub use catalog::catalog_parts_ok;
pub use catalog::{Catalog, Group, Session, groups_overlap, overlap};
use catalog::{bytes_eq, find_group, known_student};
#[cfg(verus_only)]
use catalog::{group_index, group_index_unique, groups_overlap_spec, has_group, has_student};

verus! {

pub struct Request {
    student: Vec<u8>,
    period: Vec<u8>,
    key: Vec<u8>,
    group: u32,
}

impl Request {
    pub closed spec fn student_spec(&self) -> Seq<u8> { self.student@ }
    pub closed spec fn period_spec(&self) -> Seq<u8> { self.period@ }
    pub closed spec fn key_spec(&self) -> Seq<u8> { self.key@ }
    pub closed spec fn group_spec(&self) -> u32 { self.group }

    pub fn new(student: Vec<u8>, period: Vec<u8>, key: Vec<u8>, group: u32)
        -> (result: Option<Self>)
        ensures match result {
            Some(request) => key@.len() > 0 && request.student_spec() == student@
                && request.period_spec() == period@ && request.key_spec() == key@
                && request.group_spec() == group,
            None => key@.len() == 0,
        }
    {
        if key.is_empty() {
            None
        } else {
            Some(Self { student, period, key, group })
        }
    }
}

#[derive(Clone, Copy)]
pub enum Outcome {
    Confirmed { group: u32, workshop_id: u32 },
    KeyReused,
    UnknownStudent,
    UnknownPeriod,
    UnknownGroup,
    DisabledGroup,
    DuplicateWorkshop,
    ScheduleConflict,
    Full,
}

pub struct Record {
    pub request: Request,
    pub outcome: Outcome,
}

pub struct State {
    records: Vec<Record>,
}

pub struct Enrollment<'a> {
    pub student: &'a [u8],
    pub period: &'a [u8],
    pub group: u32,
    pub workshop_id: u32,
}

pub open spec fn same_student_period(a: &Request, b: &Request) -> bool {
    a.student_spec() == b.student_spec() && a.period_spec() == b.period_spec()
}

pub open spec fn same_key(a: &Request, b: &Request) -> bool {
    same_student_period(a, b) && a.key_spec() == b.key_spec()
}

pub open spec fn key_exists(records: Seq<Record>, request: &Request) -> bool {
    exists|i: int| 0 <= i < records.len() && same_key(&(#[trigger] records[i]).request, request)
}

pub open spec fn new_key(records: Seq<Record>, request: &Request) -> bool {
    !key_exists(records, request)
}

pub open spec fn recorded_at(records: Seq<Record>, request: &Request) -> int
    recommends key_exists(records, request),
{
    choose|i: int| 0 <= i < records.len() && same_key(&records[i].request, request)
}

fn same_student_period_exec(a: &Request, b: &Request) -> (result: bool)
    ensures result == same_student_period(a, b),
{
    bytes_eq(a.student.as_slice(), b.student.as_slice())
        && bytes_eq(a.period.as_slice(), b.period.as_slice())
}

fn find_record(records: &[Record], request: &Request) -> (result: Option<usize>)
    ensures match result {
        Some(i) => i < records@.len() && same_key(&records@[i as int].request, request),
        None => new_key(records@, request),
    }
{
    let mut index = 0;
    while index < records.len()
        invariant
            index <= records@.len(),
            forall|i: int| 0 <= i < index ==> !same_key(&(#[trigger] records@[i]).request, request),
        decreases records@.len() - index,
    {
        let previous = &records[index].request;
        if same_student_period_exec(previous, request)
            && bytes_eq(previous.key.as_slice(), request.key.as_slice())
        {
            return Some(index);
        }
        index += 1;
    }
    None
}

pub open spec fn stored_workshop(record: &Record) -> Option<u32> {
    match record.outcome {
        Outcome::Confirmed { workshop_id, .. } => Some(workshop_id),
        _ => None,
    }
}

pub open spec fn occupies(record: &Record, group: u32) -> bool {
    record.outcome is Confirmed && record.request.group_spec() == group
}

pub open spec fn occupied(records: Seq<Record>, group: u32) -> nat
    decreases records.len(),
{
    if records.len() == 0 {
        0
    } else {
        occupied(records.drop_last(), group)
            + if occupies(&records.last(), group) { 1nat } else { 0nat }
    }
}

proof fn occupied_push(records: Seq<Record>, record: Record, group: u32)
    ensures
        occupied(records.push(record), group)
            == occupied(records, group) + if occupies(&record, group) { 1nat } else { 0nat },
{
    assert(records.push(record).drop_last() =~= records);
    assert(records.push(record).last() == record);
}

fn count_occupied(entries: &[Record], group: u32) -> (count: usize)
    ensures count == occupied(entries@, group),
{
    let mut count = 0;
    let mut index = 0;
    assert(entries@.take(0) =~= Seq::<Record>::empty());
    while index < entries.len()
        invariant
            count <= index <= entries@.len(),
            count == occupied(entries@.take(index as int), group),
        decreases entries@.len() - index,
    {
        let entry = &entries[index];
        if let Outcome::Confirmed { .. } = entry.outcome {
            if entry.request.group == group {
                count += 1;
            }
        }
        proof {
            let prefix = entries@.take(index as int);
            let next = entries@.take(index as int + 1);
            assert(next =~= prefix.push(*entry));
            occupied_push(prefix, *entry, group);
        }
        index += 1;
    }
    assert(entries@.take(index as int) =~= entries@);
    count
}

pub open spec fn duplicate(
    records: Seq<Record>,
    request: &Request,
    workshop: u32,
) -> bool {
    exists|i: int| 0 <= i < records.len()
        && same_student_period(&(#[trigger] records[i]).request, request)
        && stored_workshop(&records[i]) == Some(workshop)
}

pub open spec fn record_conflicts(
    catalog: &Catalog,
    entry: &Record,
    request: &Request,
    group: &Group,
) -> bool {
    let groups = catalog.groups_spec();
    let group_id = entry.request.group_spec();
    &&& entry.outcome is Confirmed
    &&& same_student_period(&entry.request, request)
    &&& has_group(groups, group_id)
    &&& groups_overlap_spec(groups[group_index(groups, group_id)].sessions@, group.sessions@)
}

pub open spec fn conflicts(
    catalog: &Catalog,
    records: Seq<Record>,
    request: &Request,
    group: &Group,
) -> bool {
    exists|i: int| 0 <= i < records.len()
        && record_conflicts(catalog, &(#[trigger] records[i]), request, group)
}

fn already_enrolled(records: &[Record], request: &Request, workshop: u32) -> (result: bool)
    ensures result == duplicate(records@, request, workshop),
{
    let mut index = 0;
    while index < records.len()
        invariant
            index <= records@.len(),
            forall|i: int| 0 <= i < index ==>
                !(same_student_period(&(#[trigger] records@[i]).request, request)
                    && stored_workshop(&records@[i]) == Some(workshop)),
        decreases records@.len() - index,
    {
        let record = &records[index];
        if let Outcome::Confirmed { workshop_id, .. } = record.outcome {
            if workshop_id == workshop && same_student_period_exec(&record.request, request) {
                assert(stored_workshop(&records@[index as int]) == Some(workshop));
                return true;
            }
        }
        index += 1;
    }
    false
}

pub open spec fn valid_record(catalog: &Catalog, record: &Record) -> bool {
    let group_id = record.request.group_spec();
    let groups = catalog.groups_spec();
    &&& record.request.key_spec().len() > 0
    &&& !(record.outcome is KeyReused)
    &&& match record.outcome {
        Outcome::Confirmed { group, workshop_id } => {
            let chosen = groups[group_index(groups, group_id)];
            &&& group == group_id
            &&& has_student(catalog.students_spec(), record.request.student_spec())
            &&& record.request.period_spec() == catalog.period_spec()
            &&& has_group(groups, group_id)
            &&& chosen.enabled
            &&& chosen.workshop_id == workshop_id
        },
        _ => true,
    }
}

pub open spec fn keys_unique(records: Seq<Record>) -> bool {
    forall|i: int, j: int| 0 <= i < j < records.len() ==>
        !same_key(&(#[trigger] records[i]).request, &(#[trigger] records[j]).request)
}

pub open spec fn admissions_compatible(catalog: &Catalog, a: &Record, b: &Record) -> bool {
    let groups = catalog.groups_spec();
    if a.outcome is Confirmed && b.outcome is Confirmed && same_student_period(&a.request, &b.request) {
        &&& stored_workshop(a) != stored_workshop(b)
        &&& !record_conflicts(
            catalog, a, &b.request, &groups[group_index(groups, b.request.group_spec())],
        )
    } else {
        true
    }
}

pub open spec fn valid_records(catalog: &Catalog, records: Seq<Record>) -> bool {
    let groups = catalog.groups_spec();
    &&& keys_unique(records)
    &&& forall|i: int| 0 <= i < records.len() ==>
        valid_record(catalog, &(#[trigger] records[i]))
    &&& forall|i: int, j: int| 0 <= i < j < records.len() ==>
        admissions_compatible(catalog, &(#[trigger] records[i]), &(#[trigger] records[j]))
    &&& forall|i: int| 0 <= i < groups.len() ==>
        occupied(records, (#[trigger] groups[i]).id) <= groups[i].capacity
}

fn schedule_conflicts(
    catalog: &Catalog,
    records: &[Record],
    request: &Request,
    group: &Group,
) -> (result: bool)
    requires catalog.valid(), valid_records(catalog, records@),
    ensures result == conflicts(catalog, records@, request, group),
{
    proof { catalog.spec_views(); }
    let mut index = 0;
    while index < records.len()
        invariant
            index <= records@.len(),
            valid_records(catalog, records@),
            catalog::distinct_groups(catalog.groups@),
            catalog.groups_spec() == catalog.groups@,
            forall|i: int| 0 <= i < index ==>
                !record_conflicts(catalog, &(#[trigger] records@[i]), request, group),
        decreases records@.len() - index,
    {
        let record = &records[index];
        if let Outcome::Confirmed { .. } = record.outcome {
            if same_student_period_exec(&record.request, request) {
                assert(valid_record(catalog, record));
                match find_group(catalog.groups.as_slice(), record.request.group) {
                    Some(previous) => {
                        proof {
                            group_index_unique(catalog.groups@, record.request.group, previous as int);
                        }
                        if groups_overlap(catalog.groups[previous].sessions.as_slice(), group.sessions.as_slice()) {
                            assert(record_conflicts(catalog, record, request, group));
                            return true;
                        }
                    },
                    None => {
                        assert(false);
                        return false;
                    },
                }
            }
        }
        index += 1;
    }
    false
}

pub open spec fn evaluate_new(catalog: &Catalog, records: Seq<Record>, request: &Request) -> Outcome {
    let group_id = request.group_spec();
    let groups = catalog.groups_spec();
    if !has_student(catalog.students_spec(), request.student_spec()) {
        Outcome::UnknownStudent
    } else if request.period_spec() != catalog.period_spec() {
        Outcome::UnknownPeriod
    } else if !has_group(groups, group_id) {
        Outcome::UnknownGroup
    } else {
        let group = &groups[group_index(groups, group_id)];
        if !group.enabled {
            Outcome::DisabledGroup
        } else if duplicate(records, request, group.workshop_id) {
            Outcome::DuplicateWorkshop
        } else if conflicts(catalog, records, request, group) {
            Outcome::ScheduleConflict
        } else if occupied(records, group_id) >= group.capacity {
            Outcome::Full
        } else {
            Outcome::Confirmed { group: group_id, workshop_id: group.workshop_id }
        }
    }
}

fn evaluate(catalog: &Catalog, entries: &[Record], request: &Request) -> (result: Outcome)
    requires catalog.valid(), valid_records(catalog, entries@),
    ensures result == evaluate_new(catalog, entries@, request),
{
    proof { catalog.spec_views(); }
    if !known_student(catalog.students.as_slice(), request.student.as_slice()) {
        return Outcome::UnknownStudent;
    }
    if !bytes_eq(catalog.period.as_slice(), request.period.as_slice()) {
        return Outcome::UnknownPeriod;
    }
    let group_index = match find_group(catalog.groups.as_slice(), request.group) {
        Some(index) => index,
        None => return Outcome::UnknownGroup,
    };
    proof {
        group_index_unique(catalog.groups@, request.group, group_index as int);
    }
    let group = &catalog.groups[group_index];
    if !group.enabled {
        return Outcome::DisabledGroup;
    }
    if already_enrolled(entries, request, group.workshop_id) {
        return Outcome::DuplicateWorkshop;
    }
    if schedule_conflicts(catalog, entries, request, group) {
        return Outcome::ScheduleConflict;
    }
    if count_occupied(entries, request.group) >= group.capacity as usize {
        return Outcome::Full;
    }
    Outcome::Confirmed { group: request.group, workshop_id: group.workshop_id }
}

pub open spec fn admissions(records: Seq<Record>) -> Seq<Record>
    decreases records.len(),
{
    if records.len() == 0 {
        Seq::<Record>::empty()
    } else {
        let prior = admissions(records.drop_last());
        if records.last().outcome is Confirmed {
            prior.push(records.last())
        } else {
            prior
        }
    }
}

proof fn admissions_push(records: Seq<Record>, record: Record)
    ensures admissions(records.push(record)) == if record.outcome is Confirmed {
        admissions(records).push(record)
    } else {
        admissions(records)
    },
{
    assert(records.push(record).drop_last() =~= records);
    assert(records.push(record).last() == record);
}

pub open spec fn step(
    catalog: &Catalog,
    records: Seq<Record>,
    request: Request,
) -> (Seq<Record>, Outcome) {
    if key_exists(records, &request) {
        let previous = records[recorded_at(records, &request)];
        let outcome = if previous.request.group_spec() == request.group_spec() {
            previous.outcome
        } else {
            Outcome::KeyReused
        };
        (records, outcome)
    } else {
        let outcome = evaluate_new(catalog, records, &request);
        (records.push(Record { request, outcome }), outcome)
    }
}

pub open spec fn admissible(catalog: &Catalog, records: Seq<Record>, request: &Request) -> bool {
    let groups = catalog.groups_spec();
    let group_id = request.group_spec();
    let group = &groups[group_index(groups, group_id)];
    &&& has_student(catalog.students_spec(), request.student_spec())
    &&& request.period_spec() == catalog.period_spec()
    &&& has_group(groups, group_id)
    &&& group.enabled
    &&& !duplicate(records, request, group.workshop_id)
    &&& !conflicts(catalog, records, request, group)
    &&& occupied(records, group_id) < group.capacity
}

pub proof fn available_first_enrollment(catalog: &Catalog, request: Request)
    requires
        has_student(catalog.students_spec(), request.student_spec()),
        request.period_spec() == catalog.period_spec(),
        has_group(catalog.groups_spec(), request.group_spec()),
        ({
            let groups = catalog.groups_spec();
            let group = groups[group_index(groups, request.group_spec())];
            group.enabled && group.capacity > 0
        }),
    ensures
        admissible(catalog, Seq::<Record>::empty(), &request),
        step(catalog, Seq::<Record>::empty(), request).1 is Confirmed,
{}

proof fn record_index_unique(records: Seq<Record>, request: &Request, index: int)
    requires
        keys_unique(records),
        0 <= index < records.len(),
        same_key(&records[index].request, request),
    ensures
        key_exists(records, request),
        recorded_at(records, request) == index,
{
    assert(same_key(&records[index].request, request));
    let selected = recorded_at(records, request);
    assert(same_key(&records[selected].request, request));
    if index < selected {
        assert(!same_key(&records[index].request, &records[selected].request));
    } else if selected < index {
        assert(!same_key(&records[selected].request, &records[index].request));
    }
}

proof fn append_preserves_invariants(catalog: &Catalog, records: Seq<Record>, record: Record)
    requires
        catalog.valid(),
        valid_records(catalog, records),
        record.request.key_spec().len() > 0,
        new_key(records, &record.request),
        record.outcome == evaluate_new(catalog, records, &record.request),
    ensures
        valid_records(catalog, records.push(record)),
{
    let next = records.push(record);
    let groups = catalog.groups_spec();
    let request = &record.request;
    let last = records.len() as int;
    let chosen = &groups[group_index(groups, request.group_spec())];
    assert(next[last] == record);
    assert(valid_record(catalog, &record));

    assert forall|i: int, j: int| 0 <= i < j < next.len() implies
        !same_key(&(#[trigger] next[i]).request, &(#[trigger] next[j]).request) by {
        assert(next[i] == records[i]);
        if j < last {
            assert(next[j] == records[j]);
        } else {
            assert(j == last);
            assert(!same_key(&records[i].request, request));
        }
    }
    assert forall|i: int| 0 <= i < next.len() implies
        valid_record(catalog, &(#[trigger] next[i])) by {
        if i < last {
            assert(next[i] == records[i]);
        } else {
            assert(i == last);
        }
    }
    assert forall|i: int, j: int| 0 <= i < j < next.len() implies
        admissions_compatible(catalog, &(#[trigger] next[i]), &(#[trigger] next[j])) by {
        assert(next[i] == records[i]);
        if j < last {
            assert(next[j] == records[j]);
        } else if record.outcome is Confirmed {
            assert(j == last);
            assert(stored_workshop(&record) == Some(chosen.workshop_id));
            if records[i].outcome is Confirmed && same_student_period(&records[i].request, request) {
                assert(!duplicate(records, request, chosen.workshop_id));
                assert(stored_workshop(&records[i]) != Some(chosen.workshop_id));
                assert(!conflicts(catalog, records, request, chosen));
                assert(!record_conflicts(catalog, &records[i], request, chosen));
            }
        }
    }
    assert forall|i: int| 0 <= i < groups.len() implies
        occupied(next, (#[trigger] groups[i]).id) <= groups[i].capacity by {
        let group = groups[i];
        occupied_push(records, record, group.id);
        if occupies(&record, group.id) {
            catalog.spec_views();
            group_index_unique(groups, group.id, i);
            assert(occupied(records, group.id) < group.capacity);
        }
    }
}

impl State {
    pub closed spec fn records_spec(&self) -> Seq<Record> { self.records@ }

    pub closed spec fn admission_spec(&self) -> Seq<Record> { admissions(self.records@) }

    pub closed spec fn invariant(&self, catalog: &Catalog) -> bool {
        catalog.valid() && valid_records(catalog, self.records@)
    }

    pub fn new(catalog: &Catalog) -> (state: Self)
        requires catalog.valid(),
        ensures state.invariant(catalog), state.records_spec().len() == 0,
    {
        let state = Self { records: Vec::new() };
        proof {
            let groups = catalog.groups_spec();
            assert forall|i: int| 0 <= i < groups.len() implies
                occupied(state.records@, (#[trigger] groups[i]).id) <= groups[i].capacity by {
                assert(occupied(state.records@, groups[i].id) == 0);
            }
        }
        state
    }

    pub fn enrollments(&self) -> (result: Vec<Enrollment<'_>>)
        ensures
            result@.len() == self.admission_spec().len(),
            forall|i: int| 0 <= i < result@.len() ==>
                enrollment_matches(&(#[trigger] result@[i]), &self.admission_spec()[i]),
    {
        let mut result = Vec::new();
        let mut index = 0;
        assert(self.records@.take(0) =~= Seq::<Record>::empty());
        while index < self.records.len()
            invariant
                index <= self.records@.len(),
                result@.len() == admissions(self.records@.take(index as int)).len(),
                forall|i: int| 0 <= i < result@.len() ==>
                    enrollment_matches(
                        &(#[trigger] result@[i]),
                        &admissions(self.records@.take(index as int))[i],
                    ),
            decreases self.records@.len() - index,
        {
            let record = &self.records[index];
            let ghost prefix = self.records@.take(index as int);
            let ghost next = self.records@.take(index as int + 1);
            let ghost old_result = result@;
            proof {
                assert(next =~= prefix.push(*record));
                admissions_push(prefix, *record);
            }
            if let Outcome::Confirmed { group, workshop_id } = record.outcome {
                result.push(Enrollment {
                    student: record.request.student.as_slice(),
                    period: record.request.period.as_slice(),
                    group,
                    workshop_id,
                });
                proof {
                    assert forall|i: int| 0 <= i < result@.len() implies
                        enrollment_matches(&(#[trigger] result@[i]), &admissions(next)[i]) by {
                        if i < old_result.len() {
                            assert(result@[i] == old_result[i]);
                            assert(admissions(next)[i] == admissions(prefix)[i]);
                        } else {
                            assert(result@[i].student@ == record.request.student_spec());
                            assert(result@[i].period@ == record.request.period_spec());
                        }
                    }
                }
            }
            index += 1;
        }
        assert(self.records@.take(index as int) =~= self.records@);
        result
    }
}

pub open spec fn enrollment_matches(enrollment: &Enrollment<'_>, record: &Record) -> bool {
    &&& enrollment.student@ == record.request.student_spec()
    &&& enrollment.period@ == record.request.period_spec()
    &&& record.outcome == Outcome::Confirmed {
        group: enrollment.group,
        workshop_id: enrollment.workshop_id,
    }
}

pub fn enroll(catalog: &Catalog, state: &mut State, request: Request) -> (result: Outcome)
    requires state.invariant(catalog), request.key_spec().len() > 0,
    ensures
        final(state).invariant(catalog),
        (final(state).records_spec(), result) == step(catalog, old(state).records_spec(), request),
        !(result is Confirmed) ==> final(state).admission_spec() == old(state).admission_spec(),
        new_key(old(state).records_spec(), &request) ==>
            ((result is Confirmed) == admissible(catalog, old(state).records_spec(), &request)),
{
    let ghost previous = state.records@;
    if let Some(index) = find_record(state.records.as_slice(), &request) {
        proof { record_index_unique(previous, &request, index as int); }
        let record = &state.records[index];
        return if record.request.group == request.group {
            record.outcome
        } else {
            Outcome::KeyReused
        };
    }
    let outcome = evaluate(catalog, state.records.as_slice(), &request);
    let record = Record { request, outcome };
    proof {
        append_preserves_invariants(catalog, previous, record);
        admissions_push(previous, record);
    }
    state.records.push(record);
    outcome
}

pub open spec fn availability(
    catalog: &Catalog,
    records: Seq<Record>,
    group_id: u32,
) -> Option<u32> {
    let groups = catalog.groups_spec();
    if has_group(groups, group_id) {
        let group = groups[group_index(groups, group_id)];
        Some((group.capacity as int - occupied(records, group_id)) as u32)
    } else {
        None
    }
}

pub fn available(catalog: &Catalog, state: &State, group_id: u32) -> (result: Option<u32>)
    requires state.invariant(catalog),
    ensures result == availability(catalog, state.records_spec(), group_id),
{
    proof { catalog.spec_views(); }
    let Some(index) = find_group(catalog.groups.as_slice(), group_id) else {
        return None;
    };
    proof { group_index_unique(catalog.groups@, group_id, index as int); }
    let group = &catalog.groups[index];
    let occupied = count_occupied(state.records.as_slice(), group_id);
    assert(super_capacity_bound(catalog, state.records@, index as int));
    Some(group.capacity - occupied as u32)
}

spec fn super_capacity_bound(catalog: &Catalog, records: Seq<Record>, index: int) -> bool {
    let group = catalog.groups_spec()[index];
    occupied(records, group.id) <= group.capacity
}

} // verus!
