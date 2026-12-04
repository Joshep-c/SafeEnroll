use std::{
    collections::{HashMap, HashSet},
    fmt,
};

use serde::{Deserialize, Serialize};

const EMBEDDED_CATALOG: &str = include_str!("../data/catalogo-unsa-2026-iii.json");
const EMBEDDED_ROSTER: &str = include_str!("../data/padron-sintetico.json");

#[derive(Debug, Deserialize, Serialize)]
pub struct Source {
    pub title: String,
    pub file_name: String,
    pub sha256: String,
    pub pages: u32,
    pub document_kind: String,
    pub announced_start: String,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Session {
    pub weekday: u8,
    pub day_label: String,
    pub start: String,
    pub end: String,
    pub venue: String,
    pub source_page: u32,
    #[serde(skip_deserializing)]
    pub start_minute: u16,
    #[serde(skip_deserializing)]
    pub end_minute: u16,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Group {
    pub id: u32,
    pub workshop_id: u32,
    pub workshop_name: String,
    pub label: String,
    pub capacity: u32,
    pub enrollment_enabled: bool,
    pub observation: Option<String>,
    pub source_page: u32,
    pub label_source_page: u32,
    pub sessions: Vec<Session>,
}

#[derive(Debug, Deserialize)]
struct CatalogDocument {
    schema_version: u32,
    period: String,
    source: Source,
    capacity_origin: String,
    groups: Vec<Group>,
}

#[derive(Debug, Deserialize)]
struct RosterDocument {
    schema_version: u32,
    period: String,
    synthetic: bool,
    student_codes: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct CatalogData {
    pub period: String,
    pub source: Source,
    pub capacity_origin: String,
    pub groups: Vec<Group>,
    pub student_codes: Vec<String>,
}

#[derive(Debug)]
pub enum CatalogError {
    Json {
        document: &'static str,
        source: serde_json::Error,
    },
    Invalid(String),
}

impl fmt::Display for CatalogError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Json { document, source } => write!(formatter, "{document}: {source}"),
            Self::Invalid(message) => formatter.write_str(message),
        }
    }
}

impl std::error::Error for CatalogError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Json { source, .. } => Some(source),
            Self::Invalid(_) => None,
        }
    }
}

impl CatalogData {
    /// Loads a fresh copy of the historical catalog and synthetic roster.
    pub fn embedded() -> Result<Self, CatalogError> {
        Self::from_json(EMBEDDED_CATALOG, EMBEDDED_ROSTER)
    }

    pub fn from_json(catalog_json: &str, roster_json: &str) -> Result<Self, CatalogError> {
        let mut catalog: CatalogDocument =
            serde_json::from_str(catalog_json).map_err(|source| CatalogError::Json {
                document: "Catálogo",
                source,
            })?;
        let roster: RosterDocument =
            serde_json::from_str(roster_json).map_err(|source| CatalogError::Json {
                document: "Padrón",
                source,
            })?;

        if catalog.schema_version != 1 || roster.schema_version != 1 {
            return Err(CatalogError::Invalid(
                "Versión de datos incompatible.".into(),
            ));
        }
        if catalog.period.trim().is_empty() || roster.period != catalog.period {
            return Err(CatalogError::Invalid(
                "El catálogo y el padrón deben pertenecer al mismo período.".into(),
            ));
        }
        if catalog.capacity_origin != "synthetic" || !roster.synthetic {
            return Err(CatalogError::Invalid(
                "El MVP requiere cupos y códigos de estudiante sintéticos.".into(),
            ));
        }
        let mut codes = HashSet::new();
        for code in &roster.student_codes {
            if code.trim().is_empty() || !codes.insert(code) {
                return Err(CatalogError::Invalid(format!(
                    "Código de estudiante vacío o repetido: {code:?}."
                )));
            }
        }

        let mut groups_seen = HashSet::new();
        let mut workshops_by_id = HashMap::new();
        let mut workshop_ids_by_name = HashMap::new();
        for group in &mut catalog.groups {
            if !groups_seen.insert(group.id) {
                return Err(group_error(group.id, "identificador repetido"));
            }
            if group.workshop_name.trim().is_empty() || group.label.trim().is_empty() {
                return Err(group_error(
                    group.id,
                    "el nombre y la etiqueta son obligatorios",
                ));
            }
            validate_group(group, catalog.source.pages)?;
            let name = group.workshop_name.as_str();
            if *workshops_by_id.entry(group.workshop_id).or_insert(name) != name
                || *workshop_ids_by_name
                    .entry(name)
                    .or_insert(group.workshop_id)
                    != group.workshop_id
            {
                return Err(group_error(group.id, "identidad de taller inconsistente"));
            }
        }

        Ok(Self {
            period: catalog.period,
            source: catalog.source,
            capacity_origin: catalog.capacity_origin,
            groups: catalog.groups,
            student_codes: roster.student_codes,
        })
    }

    pub fn group(&self, id: u32) -> Option<&Group> {
        self.groups.iter().find(|group| group.id == id)
    }

    /// Sets a synthetic capacity before constructing the immutable runtime catalog.
    pub fn with_capacity(mut self, id: u32, capacity: u32) -> Result<Self, CatalogError> {
        let group = self
            .groups
            .iter_mut()
            .find(|group| group.id == id)
            .ok_or_else(|| group_error(id, "identificador inexistente"))?;
        group.capacity = capacity;
        Ok(self)
    }
}

fn validate_group(group: &mut Group, pages: u32) -> Result<(), CatalogError> {
    let page_is_valid = |page| (1..=pages).contains(&page);
    if !page_is_valid(group.source_page) || !page_is_valid(group.label_source_page) {
        return Err(group_error(group.id, "página de origen fuera de rango"));
    }
    if group.sessions.is_empty() {
        return Err(group_error(group.id, "se requiere al menos una sesión"));
    }
    for session in &mut group.sessions {
        let (Some(start), Some(end)) = (parse_minute(&session.start), parse_minute(&session.end))
        else {
            return Err(group_error(group.id, "las horas deben tener formato HH:MM"));
        };
        let day_from_label = match session.day_label.as_str() {
            "LUNES" => 1,
            "MARTES" => 2,
            "MIÉRCOLES" | "MIERCOLES" => 3,
            "JUEVES" => 4,
            "VIERNES" => 5,
            "SÁBADO" | "SABADO" => 6,
            "DOMINGO" => 7,
            _ => return Err(group_error(group.id, "día de sesión no reconocido")),
        };
        if day_from_label != session.weekday
            || start >= end
            || session.venue.trim().is_empty()
            || !page_is_valid(session.source_page)
        {
            return Err(group_error(group.id, "sesión inconsistente"));
        }
        session.start_minute = start;
        session.end_minute = end;
    }
    Ok(())
}

fn parse_minute(value: &str) -> Option<u16> {
    let &[h1, h2, b':', m1, m2] = value.as_bytes() else {
        return None;
    };
    if ![h1, h2, m1, m2].iter().all(u8::is_ascii_digit) {
        return None;
    }
    let digits = |first, second| u16::from(first - b'0') * 10 + u16::from(second - b'0');
    let hour = digits(h1, h2);
    let minute = digits(m1, m2);
    if (hour < 24 && minute < 60) || (hour == 24 && minute == 0) {
        Some(hour * 60 + minute)
    } else {
        None
    }
}

fn group_error(id: u32, description: &str) -> CatalogError {
    CatalogError::Invalid(format!("Grupo {id}: {description}."))
}

#[cfg(test)]
mod tests {
    use super::{CatalogData, EMBEDDED_CATALOG, EMBEDDED_ROSTER, parse_minute};

    #[test]
    fn historical_source_and_synthetic_roster_are_loaded() {
        let data = CatalogData::embedded().unwrap();
        assert_eq!(data.period, "2026-III");
        assert_eq!(data.groups.len(), 287);
        assert_eq!(
            data.groups
                .iter()
                .map(|group| group.sessions.len())
                .sum::<usize>(),
            574
        );
        assert_eq!(data.student_codes.len(), 1000);
        assert_eq!(data.group(8).unwrap().label_source_page, 2);

        let observed = data.group(281).unwrap();
        assert!(!observed.enrollment_enabled);
        assert!(observed.observation.is_some());
        assert_eq!(observed.sessions[0].start, "03:40");
        assert_eq!(observed.sessions[0].start_minute, 220);
        assert_eq!(observed.sessions[0].end_minute, 287);
    }

    #[test]
    fn synthetic_capacity_is_set_before_using_a_fixture() {
        let fixture = CatalogData::embedded()
            .unwrap()
            .with_capacity(1, 0)
            .unwrap();
        assert_eq!(fixture.group(1).unwrap().capacity, 0);
        assert_eq!(fixture.group(2).unwrap().capacity, 30);
        assert_eq!(
            CatalogData::embedded().unwrap().group(1).unwrap().capacity,
            30
        );
        assert!(fixture.with_capacity(0, 1).is_err());
    }

    #[test]
    fn rejects_duplicate_students_and_inconsistent_weekdays() {
        let duplicate = EMBEDDED_ROSTER.replace("DEMO-0002", "DEMO-0001");
        assert!(CatalogData::from_json(EMBEDDED_CATALOG, &duplicate).is_err());

        let invalid_day = EMBEDDED_CATALOG.replacen("\"weekday\": 2", "\"weekday\": 1", 1);
        assert!(CatalogData::from_json(&invalid_day, EMBEDDED_ROSTER).is_err());
    }

    #[test]
    fn parses_exact_clock_fields_including_end_of_day() {
        assert_eq!(parse_minute("00:00"), Some(0));
        assert_eq!(parse_minute("23:59"), Some(1439));
        assert_eq!(parse_minute("24:00"), Some(1440));
        for invalid in ["8:00", "24:01", "20:60", "８:00"] {
            assert_eq!(parse_minute(invalid), None);
        }
    }
}
