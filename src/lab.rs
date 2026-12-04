use std::{
    collections::{HashMap, HashSet},
    fmt,
    sync::Arc,
    time::Instant,
};

use serde::Serialize;
use tokio::{
    sync::{Barrier, Mutex},
    task::JoinSet,
};

use crate::catalog::{CatalogData, Group};

const PRIMARY: u32 = 1;
const LAB_SEED: &str = "LAB-RESERVA";
const MAX_REQUESTS: usize = 1000;

pub trait LabService: Send + Sync + 'static {
    fn enroll(&self, student: &str, period: &str, key: &str, group: u32) -> Option<bool>;
    fn snapshot(&self) -> Option<LabSnapshot>;
}

#[derive(Debug, Clone)]
pub struct LabEnrollment {
    pub student: String,
    pub group: u32,
}

#[derive(Debug)]
pub struct LabSnapshot {
    pub enrollments: Vec<LabEnrollment>,
    pub available: Vec<(u32, i64)>,
}

#[derive(Debug, Serialize)]
pub struct LabReport {
    pub scenario: &'static str,
    pub group_ids: Vec<u32>,
    pub protected: Metrics,
    pub reference: Metrics,
}

#[derive(Debug, Serialize)]
pub struct Metrics {
    pub requests: usize,
    pub accepted: usize,
    pub rejected: usize,
    pub capacity: u64,
    pub initial_occupied: u64,
    pub final_occupied: u64,
    pub initial_available: i64,
    pub final_available: i64,
    pub violations: Vec<&'static str>,
    pub elapsed_ms: f64,
}

#[derive(Debug)]
pub enum LabError {
    InvalidInput(&'static str),
    Fixture(String),
    Execution(String),
}

impl fmt::Display for LabError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidInput(message) => formatter.write_str(message),
            Self::Fixture(message) | Self::Execution(message) => formatter.write_str(message),
        }
    }
}

impl std::error::Error for LabError {}

struct Scenario {
    name: &'static str,
    group_ids: Vec<u32>,
    count: usize,
}

#[derive(Clone)]
struct Attempt {
    student: String,
    key: String,
    group: u32,
}

impl Scenario {
    fn parse(name: &str, requests: Option<usize>) -> Result<Self, LabError> {
        let (name, group_ids, minimum, default) = match name {
            "normal" => ("normal", vec![PRIMARY], 1, 1),
            "exact" => ("exact", vec![PRIMARY], 1, 30),
            "over-demand" => ("over-demand", vec![PRIMARY], 1, 100),
            "last-seat" => ("last-seat", vec![PRIMARY], 2, 2),
            "duplicate" => ("duplicate", vec![PRIMARY], 2, 2),
            "same-workshop" => ("same-workshop", vec![PRIMARY, 2], 2, 2),
            "overlap" => ("overlap", vec![15, 17], 2, 2),
            "adjacent" => ("adjacent", vec![PRIMARY, 199], 2, 2),
            "idempotent" => ("idempotent", vec![PRIMARY], 2, 2),
            _ => {
                return Err(LabError::InvalidInput(
                    "Escenario de laboratorio desconocido.",
                ));
            }
        };
        let count = requests.unwrap_or(default);
        if !(minimum..=MAX_REQUESTS).contains(&count) {
            return Err(LabError::InvalidInput(if minimum == 1 {
                "Este escenario admite de 1 a 1000 solicitudes."
            } else {
                "Este escenario admite de 2 a 1000 solicitudes."
            }));
        }
        Ok(Self {
            name,
            group_ids,
            count,
        })
    }

    fn catalog(&self) -> Result<CatalogData, LabError> {
        let mut catalog = CatalogData::embedded().map_err(catalog_error)?;
        // The count is limited to 1000 before we construct any fixture.
        let count = self.count as u32;
        let capacity = match self.name {
            "normal" => Some(count.max(30)),
            "exact" => Some(count),
            "over-demand" => Some((count - 1).min(30)),
            "last-seat" => {
                catalog.student_codes.push(LAB_SEED.into());
                Some(2)
            }
            _ => None,
        };
        if let Some(capacity) = capacity {
            catalog = catalog
                .with_capacity(PRIMARY, capacity)
                .map_err(catalog_error)?;
        }
        if catalog.student_codes.len() < self.count
            || self.group_ids.iter().any(|id| catalog.group(*id).is_none())
        {
            return Err(LabError::Fixture(
                "El catálogo o el padrón no cubren el escenario.".into(),
            ));
        }
        Ok(catalog)
    }

    fn attempts(&self, catalog: &CatalogData) -> Vec<Attempt> {
        let distinct_students =
            matches!(self.name, "normal" | "exact" | "over-demand" | "last-seat");
        (0..self.count)
            .map(|index| Attempt {
                student: catalog.student_codes[if distinct_students { index } else { 0 }].clone(),
                key: if self.name == "idempotent" {
                    "lab-reintento".into()
                } else {
                    format!("lab-{}", index + 1)
                },
                group: self.group_ids[index % self.group_ids.len()],
            })
            .collect()
    }

    fn expected(&self, capacity: u64) -> (usize, u64) {
        match self.name {
            "last-seat" | "duplicate" | "same-workshop" | "overlap" => (1, 1),
            "adjacent" => (2, 2),
            "idempotent" => (self.count, 1),
            _ => {
                let accepted = self.count.min(capacity as usize);
                (accepted, accepted as u64)
            }
        }
    }
}

/// The factory builds a fresh verified service. No state from normal enrollments enters the lab.
pub async fn run<S: LabService>(
    scenario: &str,
    requests: Option<usize>,
    build: impl FnOnce(CatalogData) -> Option<S>,
) -> Result<LabReport, LabError> {
    let scenario = Scenario::parse(scenario, requests)?;
    let catalog = Arc::new(scenario.catalog()?);
    let attempts = scenario.attempts(&catalog);
    let service = build(scenario.catalog()?).ok_or_else(|| {
        LabError::Fixture("El servicio verificado rechazó el catálogo de laboratorio.".into())
    })?;
    let protected = run_protected(&scenario, &catalog, &attempts, Arc::new(service)).await?;
    let reference = run_reference(&scenario, catalog, attempts).await?;
    Ok(LabReport {
        scenario: scenario.name,
        group_ids: scenario.group_ids,
        protected,
        reference,
    })
}

async fn run_protected<S: LabService>(
    scenario: &Scenario,
    catalog: &CatalogData,
    attempts: &[Attempt],
    service: Arc<S>,
) -> Result<Metrics, LabError> {
    let period: Arc<str> = Arc::from(catalog.period.as_str());
    let initial_service = Arc::clone(&service);
    let initial_period = Arc::clone(&period);
    let needs_seed = scenario.name == "last-seat";
    let initial = tokio::task::spawn_blocking(move || {
        if needs_seed
            && initial_service.enroll(LAB_SEED, &initial_period, "lab-reserva", PRIMARY)
                != Some(true)
        {
            return Err(LabError::Execution(
                "Falló la reserva inicial del laboratorio.".into(),
            ));
        }
        initial_service.snapshot().ok_or_else(missing_result)
    })
    .await
    .map_err(task_error)??;

    let start = Arc::new(Barrier::new(attempts.len() + 1));
    let mut tasks = JoinSet::new();
    for attempt in attempts.iter().cloned() {
        let start = Arc::clone(&start);
        let service = Arc::clone(&service);
        let period = Arc::clone(&period);
        tasks.spawn(async move {
            start.wait().await;
            tokio::task::spawn_blocking(move || {
                service
                    .enroll(&attempt.student, &period, &attempt.key, attempt.group)
                    .ok_or_else(missing_result)
            })
            .await
            .map_err(task_error)?
        });
    }
    let clock = Instant::now();
    start.wait().await;
    let accepted = count_acceptances(&mut tasks).await?;
    let elapsed_ms = clock.elapsed().as_secs_f64() * 1000.0;
    let final_state =
        tokio::task::spawn_blocking(move || service.snapshot().ok_or_else(missing_result))
            .await
            .map_err(task_error)??;
    measure(
        scenario,
        catalog,
        initial,
        final_state,
        accepted,
        elapsed_ms,
    )
}

async fn run_reference(
    scenario: &Scenario,
    catalog: Arc<CatalogData>,
    attempts: Vec<Attempt>,
) -> Result<Metrics, LabError> {
    let mut seeded = Vec::new();
    if scenario.name == "last-seat" {
        seeded.push(LabEnrollment {
            student: LAB_SEED.into(),
            group: PRIMARY,
        });
    }
    let initial = reference_snapshot(&catalog, seeded.clone());
    let enrollments = Arc::new(Mutex::new(seeded));
    let start = Arc::new(Barrier::new(attempts.len() + 1));
    let all_decided = Arc::new(Barrier::new(attempts.len()));
    let mut tasks = JoinSet::new();
    for attempt in attempts {
        let catalog = Arc::clone(&catalog);
        let start = Arc::clone(&start);
        let all_decided = Arc::clone(&all_decided);
        let enrollments = Arc::clone(&enrollments);
        tasks.spawn(async move {
            start.wait().await;
            let allowed = {
                let before = enrollments.lock().await;
                reference_decision(&catalog, &before, &attempt)
            };
            // This in-process control deliberately separates the decision from the write.
            all_decided.wait().await;
            if allowed {
                enrollments.lock().await.push(LabEnrollment {
                    student: attempt.student,
                    group: attempt.group,
                });
            }
            Ok(allowed)
        });
    }
    let clock = Instant::now();
    start.wait().await;
    let accepted = count_acceptances(&mut tasks).await?;
    let elapsed_ms = clock.elapsed().as_secs_f64() * 1000.0;
    let final_state = reference_snapshot(&catalog, enrollments.lock().await.clone());
    measure(
        scenario,
        &catalog,
        initial,
        final_state,
        accepted,
        elapsed_ms,
    )
}

fn reference_decision(catalog: &CatalogData, state: &[LabEnrollment], attempt: &Attempt) -> bool {
    let Some(group) = catalog.group(attempt.group) else {
        return false;
    };
    group.enrollment_enabled
        && catalog.student_codes.contains(&attempt.student)
        && occupancy(state, group.id) < u64::from(group.capacity)
        && !state
            .iter()
            .filter(|row| row.student == attempt.student)
            .any(|row| {
                catalog.group(row.group).is_some_and(|existing| {
                    existing.workshop_id == group.workshop_id || groups_overlap(existing, group)
                })
            })
}

fn reference_snapshot(catalog: &CatalogData, enrollments: Vec<LabEnrollment>) -> LabSnapshot {
    let available = catalog
        .groups
        .iter()
        .map(|group| {
            (
                group.id,
                i64::from(group.capacity) - occupancy(&enrollments, group.id) as i64,
            )
        })
        .collect();
    LabSnapshot {
        enrollments,
        available,
    }
}

async fn count_acceptances(tasks: &mut JoinSet<Result<bool, LabError>>) -> Result<usize, LabError> {
    let mut accepted = 0;
    while let Some(result) = tasks.join_next().await {
        if result.map_err(task_error)?? {
            accepted += 1;
        }
    }
    Ok(accepted)
}

fn measure(
    scenario: &Scenario,
    catalog: &CatalogData,
    initial: LabSnapshot,
    final_state: LabSnapshot,
    accepted: usize,
    elapsed_ms: f64,
) -> Result<Metrics, LabError> {
    let mut capacity = 0;
    let mut initial_occupied = 0;
    let mut final_occupied = 0;
    let mut initial_available = 0;
    let mut final_available = 0;
    let mut violations = Vec::new();
    let mut exceed_capacity = false;
    let mut inconsistent = false;

    for id in &scenario.group_ids {
        let group = catalog.group(*id).ok_or_else(missing_result)?;
        let initial_count = occupancy(&initial.enrollments, *id);
        let final_count = occupancy(&final_state.enrollments, *id);
        let initial_balance = available(&initial, *id)?;
        let final_balance = available(&final_state, *id)?;
        capacity += u64::from(group.capacity);
        initial_occupied += initial_count;
        final_occupied += final_count;
        initial_available += initial_balance;
        final_available += final_balance;
        exceed_capacity |= final_count > u64::from(group.capacity);
        inconsistent |= final_balance != i64::from(group.capacity) - final_count as i64;
    }
    if exceed_capacity {
        violations.push("capacidad");
    }
    if inconsistent {
        violations.push("disponibilidad");
    }
    check_enrollments(catalog, &final_state.enrollments, &mut violations);

    let (expected_accepted, expected_new) = scenario.expected(capacity);
    if accepted > expected_accepted {
        violations.push("aceptación indebida");
    } else if accepted < expected_accepted {
        violations.push("rechazo injustificado");
    }
    if final_occupied.checked_sub(initial_occupied) != Some(expected_new) {
        violations.push(if scenario.name == "idempotent" {
            "idempotencia"
        } else {
            "ocupación final"
        });
    }
    Ok(Metrics {
        requests: scenario.count,
        accepted,
        rejected: scenario.count - accepted,
        capacity,
        initial_occupied,
        final_occupied,
        initial_available,
        final_available,
        violations,
        elapsed_ms,
    })
}

fn check_enrollments(
    catalog: &CatalogData,
    enrollments: &[LabEnrollment],
    violations: &mut Vec<&'static str>,
) {
    let mut unique_workshops = HashSet::new();
    let mut groups_by_student = HashMap::<&str, Vec<&Group>>::new();
    let mut invalid_reference = false;
    let mut duplicate = false;
    let mut overlap = false;
    for row in enrollments {
        let Some(group) = catalog.group(row.group) else {
            invalid_reference = true;
            continue;
        };
        invalid_reference |=
            !group.enrollment_enabled || !catalog.student_codes.contains(&row.student);
        duplicate |= !unique_workshops.insert((row.student.as_str(), group.workshop_id));
        let previous = groups_by_student.entry(row.student.as_str()).or_default();
        overlap |= previous.iter().any(|other| groups_overlap(other, group));
        previous.push(group);
    }
    if invalid_reference {
        violations.push("referencias");
    }
    if duplicate {
        violations.push("unicidad");
    }
    if overlap {
        violations.push("cruces");
    }
}

fn groups_overlap(first: &Group, second: &Group) -> bool {
    first.sessions.iter().any(|a| {
        second.sessions.iter().any(|b| {
            a.weekday == b.weekday && a.start_minute < b.end_minute && b.start_minute < a.end_minute
        })
    })
}

fn occupancy(enrollments: &[LabEnrollment], group: u32) -> u64 {
    enrollments.iter().filter(|row| row.group == group).count() as u64
}

fn available(snapshot: &LabSnapshot, group: u32) -> Result<i64, LabError> {
    snapshot
        .available
        .iter()
        .find_map(|&(id, balance)| (id == group).then_some(balance))
        .ok_or_else(missing_result)
}

fn task_error(error: tokio::task::JoinError) -> LabError {
    LabError::Execution(format!("Una tarea del laboratorio no terminó: {error}."))
}

fn catalog_error(error: crate::catalog::CatalogError) -> LabError {
    LabError::Fixture(error.to_string())
}

fn missing_result() -> LabError {
    LabError::Execution("El escenario no pudo obtener un resultado completo.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn reference_split_reports_over_capacity_on_the_last_seat() {
        let scenario = Scenario::parse("last-seat", None).unwrap();
        let catalog = Arc::new(scenario.catalog().unwrap());
        let attempts = scenario.attempts(&catalog);
        let report = run_reference(&scenario, catalog, attempts).await.unwrap();
        assert_eq!(report.initial_occupied, 1);
        assert_eq!(report.initial_available, 1);
        assert_eq!(report.accepted, 2);
        assert_eq!(report.final_occupied, 3);
        assert_eq!(report.final_available, -1);
        assert!(report.violations.contains(&"capacidad"));
    }

    #[tokio::test]
    async fn adjacent_sessions_do_not_conflict_in_the_catalog_fixture() {
        let scenario = Scenario::parse("adjacent", None).unwrap();
        let catalog = Arc::new(scenario.catalog().unwrap());
        let attempts = scenario.attempts(&catalog);
        let report = run_reference(&scenario, catalog, attempts).await.unwrap();
        assert_eq!(report.accepted, 2);
        assert!(report.violations.is_empty());
    }
}
