use vstd::prelude::*;

verus! {

#[derive(Clone, Copy)]
pub struct Session {
    pub weekday: u8,
    pub start_minute: u16,
    pub end_minute: u16,
}

pub struct Group {
    pub id: u32,
    pub workshop_id: u32,
    pub capacity: u32,
    pub enabled: bool,
    pub sessions: Vec<Session>,
}

pub struct Catalog {
    pub(crate) period: Vec<u8>,
    pub(crate) students: Vec<Vec<u8>>,
    pub(crate) groups: Vec<Group>,
}

pub open spec fn valid_session(session: Session) -> bool {
    1 <= session.weekday <= 7
        && session.start_minute < session.end_minute <= 1440
}

pub open spec fn overlap_spec(a: Session, b: Session) -> bool {
    a.weekday == b.weekday
        && a.start_minute < b.end_minute
        && b.start_minute < a.end_minute
}

pub open spec fn session_conflicts(session: Session, sessions: Seq<Session>) -> bool {
    exists|i: int| 0 <= i < sessions.len() && overlap_spec(session, #[trigger] sessions[i])
}

pub open spec fn groups_overlap_spec(a: Seq<Session>, b: Seq<Session>) -> bool {
    exists|i: int| 0 <= i < a.len() && session_conflicts(#[trigger] a[i], b)
}

pub fn overlap(a: &Session, b: &Session) -> (result: bool)
    ensures result == overlap_spec(*a, *b),
{
    a.weekday == b.weekday
        && a.start_minute < b.end_minute
        && b.start_minute < a.end_minute
}

fn conflicts_with_session(session: &Session, sessions: &[Session]) -> (result: bool)
    ensures result == session_conflicts(*session, sessions@),
{
    let mut index = 0;
    while index < sessions.len()
        invariant
            index <= sessions@.len(),
            forall|i: int| 0 <= i < index ==>
                !overlap_spec(*session, #[trigger] sessions@[i]),
        decreases sessions@.len() - index,
    {
        if overlap(session, &sessions[index]) {
            assert(overlap_spec(*session, sessions@[index as int]));
            return true;
        }
        index += 1;
    }
    false
}

pub fn groups_overlap(a: &[Session], b: &[Session]) -> (result: bool)
    ensures result == groups_overlap_spec(a@, b@),
{
    let mut index = 0;
    while index < a.len()
        invariant
            index <= a@.len(),
            forall|i: int| 0 <= i < index ==> !session_conflicts(#[trigger] a@[i], b@),
        decreases a@.len() - index,
    {
        if conflicts_with_session(&a[index], b) {
            assert(session_conflicts(a@[index as int], b@));
            return true;
        }
        index += 1;
    }
    false
}

pub(crate) fn bytes_eq(a: &[u8], b: &[u8]) -> (result: bool)
    ensures result == (a@ == b@),
{
    if a.len() != b.len() {
        return false;
    }
    let mut index = 0;
    while index < a.len()
        invariant
            a@.len() == b@.len(),
            index <= a@.len(),
            forall|i: int| 0 <= i < index ==> #[trigger] a@[i] == b@[i],
        decreases a@.len() - index,
    {
        if a[index] != b[index] {
            assert(a@[index as int] != b@[index as int]);
            return false;
        }
        index += 1;
    }
    assert(a@ =~= b@);
    true
}

pub open spec fn has_student(codes: Seq<Vec<u8>>, code: Seq<u8>) -> bool {
    exists|i: int| 0 <= i < codes.len() && (#[trigger] codes[i])@ == code
}

pub(crate) fn known_student(codes: &[Vec<u8>], code: &[u8]) -> (result: bool)
    ensures result == has_student(codes@, code@),
{
    let mut index = 0;
    while index < codes.len()
        invariant
            index <= codes@.len(),
            forall|i: int| 0 <= i < index ==> (#[trigger] codes@[i])@ != code@,
        decreases codes@.len() - index,
    {
        if bytes_eq(codes[index].as_slice(), code) {
            assert(codes@[index as int]@ == code@);
            return true;
        }
        index += 1;
    }
    false
}

pub open spec fn group_index_spec(groups: Seq<Group>, id: u32, index: int) -> bool {
    0 <= index < groups.len() && groups[index].id == id
}

pub open spec fn has_group(groups: Seq<Group>, id: u32) -> bool {
    exists|i: int| #[trigger] group_index_spec(groups, id, i)
}

pub open spec fn group_index(groups: Seq<Group>, id: u32) -> int
    recommends has_group(groups, id),
{
    choose|i: int| group_index_spec(groups, id, i)
}

pub(crate) fn find_group(groups: &[Group], id: u32) -> (result: Option<usize>)
    ensures match result {
        Some(i) => group_index_spec(groups@, id, i as int),
        None => !has_group(groups@, id),
    }
{
    let mut index = 0;
    while index < groups.len()
        invariant
            index <= groups@.len(),
            forall|i: int| 0 <= i < index ==> (#[trigger] groups@[i]).id != id,
        decreases groups@.len() - index,
    {
        if groups[index].id == id {
            return Some(index);
        }
        index += 1;
    }
    assert forall|i: int| !(#[trigger] group_index_spec(groups@, id, i)) by {
        if 0 <= i < groups@.len() {
            assert(groups@[i].id != id);
        }
    }
    None
}

pub open spec fn distinct_groups(groups: Seq<Group>) -> bool {
    forall|i: int, j: int| 0 <= i < j < groups.len() ==>
        (#[trigger] groups[i]).id != (#[trigger] groups[j]).id
}

pub proof fn group_index_unique(groups: Seq<Group>, id: u32, index: int)
    requires
        distinct_groups(groups),
        group_index_spec(groups, id, index),
    ensures
        has_group(groups, id),
        group_index(groups, id) == index,
{
    assert(group_index_spec(groups, id, index));
    let chosen = group_index(groups, id);
    assert(group_index_spec(groups, id, chosen));
    if chosen < index {
        assert(groups[chosen].id != groups[index].id);
    } else if index < chosen {
        assert(groups[index].id != groups[chosen].id);
    }
}

pub open spec fn distinct_students(students: Seq<Vec<u8>>) -> bool {
    forall|i: int, j: int| 0 <= i < j < students.len() ==>
        (#[trigger] students[i])@ != (#[trigger] students[j])@
}

pub open spec fn valid_group(group: Group) -> bool {
    &&& group.sessions@.len() > 0
    &&& forall|i: int| 0 <= i < group.sessions@.len() ==>
        valid_session(#[trigger] group.sessions@[i])
    &&& group.enabled ==> forall|i: int, j: int| 0 <= i < j < group.sessions@.len() ==>
        !overlap_spec(#[trigger] group.sessions@[i], #[trigger] group.sessions@[j])
}

pub open spec fn catalog_parts_ok(
    period: Seq<u8>,
    students: Seq<Vec<u8>>,
    groups: Seq<Group>,
) -> bool {
    &&& period.len() > 0
    &&& groups.len() > 0
    &&& distinct_students(students)
    &&& distinct_groups(groups)
    &&& forall|i: int| 0 <= i < students.len() ==> (#[trigger] students[i])@.len() > 0
    &&& forall|i: int| 0 <= i < groups.len() ==> valid_group(#[trigger] groups[i])
}

fn group_is_valid(group: &Group) -> (result: bool)
    ensures result == valid_group(*group),
{
    let sessions = group.sessions.as_slice();
    if sessions.is_empty() {
        return false;
    }
    let mut index = 0;
    while index < sessions.len()
        invariant
            sessions@ == group.sessions@,
            index <= sessions@.len(),
            forall|i: int| 0 <= i < index ==> valid_session(#[trigger] sessions@[i]),
            group.enabled ==> forall|i: int, j: int|
                0 <= i < j < index ==>
                    !overlap_spec(#[trigger] sessions@[i], #[trigger] sessions@[j]),
        decreases sessions@.len() - index,
    {
        let session = &sessions[index];
        if session.weekday < 1 || session.weekday > 7
            || session.start_minute >= session.end_minute || session.end_minute > 1440
        {
            assert(!valid_session(sessions@[index as int]));
            return false;
        }
        if group.enabled {
            let mut previous = 0;
            while previous < index
                invariant
                    group.enabled,
                    index < sessions@.len(),
                    sessions@ == group.sessions@,
                    previous <= index,
                    session == &sessions@[index as int],
                    forall|i: int| 0 <= i < previous ==>
                        !overlap_spec(#[trigger] sessions@[i], *session),
                decreases index - previous,
            {
                if overlap(&sessions[previous], session) {
                    assert(overlap_spec(sessions@[previous as int], sessions@[index as int]));
                    return false;
                }
                previous += 1;
            }
        }
        index += 1;
    }
    true
}

impl Catalog {
    pub closed spec fn period_spec(&self) -> Seq<u8> {
        self.period@
    }

    pub closed spec fn students_spec(&self) -> Seq<Vec<u8>> {
        self.students@
    }

    pub closed spec fn groups_spec(&self) -> Seq<Group> {
        self.groups@
    }

    pub closed spec fn valid(&self) -> bool {
        catalog_parts_ok(self.period@, self.students@, self.groups@)
    }

    pub fn new(period: Vec<u8>, students: Vec<Vec<u8>>, groups: Vec<Group>)
        -> (result: Option<Self>)
        ensures match result {
            Some(catalog) => catalog.valid()
                && catalog.period_spec() == period@
                && catalog.students_spec() == students@
                && catalog.groups_spec() == groups@,
            None => !catalog_parts_ok(period@, students@, groups@),
        }
    {
        if period.is_empty() || groups.is_empty() {
            return None;
        }

        let mut index = 0;
        while index < students.len()
            invariant
                0 <= index <= students@.len(),
                forall|i: int| 0 <= i < index ==> (#[trigger] students@[i])@.len() > 0,
                forall|i: int, j: int| 0 <= i < j < index ==>
                    (#[trigger] students@[i])@ != (#[trigger] students@[j])@,
            decreases students@.len() - index,
        {
            if students[index].is_empty() {
                assert(students@[index as int]@.len() == 0);
                return None;
            }
            let mut previous = 0;
            while previous < index
                invariant
                    previous <= index < students@.len(),
                    forall|i: int| 0 <= i < previous ==>
                        (#[trigger] students@[i])@ != students@[index as int]@,
                decreases index - previous,
            {
                if bytes_eq(students[previous].as_slice(), students[index].as_slice()) {
                    assert(students@[previous as int]@ == students@[index as int]@);
                    return None;
                }
                previous += 1;
            }
            index += 1;
        }

        let mut index = 0;
        while index < groups.len()
            invariant
                index <= groups@.len(),
                forall|i: int| 0 <= i < index ==> valid_group(#[trigger] groups@[i]),
                forall|i: int, j: int| 0 <= i < j < index ==>
                    (#[trigger] groups@[i]).id != (#[trigger] groups@[j]).id,
            decreases groups@.len() - index,
        {
            if !group_is_valid(&groups[index]) {
                assert(!valid_group(groups@[index as int]));
                return None;
            }
            let mut previous = 0;
            while previous < index
                invariant
                    previous <= index < groups@.len(),
                    forall|i: int| 0 <= i < previous ==>
                        (#[trigger] groups@[i]).id != groups@[index as int].id,
                decreases index - previous,
            {
                if groups[previous].id == groups[index].id {
                    assert(groups@[previous as int].id == groups@[index as int].id);
                    return None;
                }
                previous += 1;
            }
            index += 1;
        }

        Some(Self { period, students, groups })
    }

    pub(crate) proof fn spec_views(&self)
        ensures
            self.period_spec() == self.period@,
            self.students_spec() == self.students@,
            self.groups_spec() == self.groups@,
            self.valid() ==> distinct_groups(self.groups_spec()),
    {}
}

} // verus!
