use safeenroll_domain::{
    Catalog, Group, Outcome, Request, Session,
    concurrent::{EnrollmentStore, Snapshot},
};

use crate::{
    catalog::CatalogData,
    lab::{LabEnrollment, LabService, LabSnapshot},
};

pub struct EnrollmentService {
    pub catalog: CatalogData,
    group_ids: Vec<u32>,
    store: EnrollmentStore,
}

impl EnrollmentService {
    pub fn new(catalog: CatalogData) -> Option<Self> {
        let groups = catalog
            .groups
            .iter()
            .map(|group| Group {
                id: group.id,
                workshop_id: group.workshop_id,
                capacity: group.capacity,
                enabled: group.enrollment_enabled,
                sessions: group
                    .sessions
                    .iter()
                    .map(|session| Session {
                        weekday: session.weekday,
                        start_minute: session.start_minute,
                        end_minute: session.end_minute,
                    })
                    .collect(),
            })
            .collect();
        let domain_catalog = Catalog::new(
            catalog.period.as_bytes().to_vec(),
            catalog
                .student_codes
                .iter()
                .map(|code| code.as_bytes().to_vec())
                .collect(),
            groups,
        )?;
        let group_ids = catalog.groups.iter().map(|group| group.id).collect();
        Some(Self {
            catalog,
            group_ids,
            store: EnrollmentStore::new(domain_catalog),
        })
    }

    pub fn enroll(&self, student: &str, period: &str, key: &str, group: u32) -> Option<Outcome> {
        let request = Request::new(
            student.as_bytes().to_vec(),
            period.as_bytes().to_vec(),
            key.as_bytes().to_vec(),
            group,
        )?;
        Some(self.store.enroll(request))
    }

    pub fn catalog_snapshot(&self) -> Snapshot {
        self.store.snapshot(None, &self.group_ids)
    }

    pub fn student_snapshot(&self, student: &str) -> Snapshot {
        self.store.snapshot(Some(student.as_bytes()), &[])
    }
}

impl LabService for EnrollmentService {
    fn enroll(&self, student: &str, period: &str, key: &str, group: u32) -> Option<bool> {
        Self::enroll(self, student, period, key, group)
            .map(|outcome| matches!(outcome, Outcome::Confirmed { .. }))
    }

    fn snapshot(&self) -> Option<LabSnapshot> {
        let state = self.catalog_snapshot();
        let enrollments = state
            .enrollments
            .into_iter()
            .map(|row| {
                Some(LabEnrollment {
                    student: String::from_utf8(row.student).ok()?,
                    group: row.group,
                })
            })
            .collect::<Option<Vec<_>>>()?;
        Some(LabSnapshot {
            enrollments,
            available: state
                .groups
                .into_iter()
                .map(|group| (group.group, i64::from(group.available)))
                .collect(),
        })
    }
}
