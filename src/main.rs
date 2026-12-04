mod catalog;
mod lab;
mod service;

use std::{collections::BTreeMap, env, io, net::Ipv4Addr, sync::Arc};

use axum::{
    Json, Router,
    extract::{Path, State, rejection::JsonRejection},
    http::{StatusCode, header},
    response::{Html, IntoResponse, Response},
    routing::{get, post},
};
use safeenroll_domain::Outcome;
use serde::{Deserialize, Serialize};
use tokio::{net::TcpListener, task::spawn_blocking};

use catalog::{CatalogData, Group, Source};
use service::EnrollmentService;

#[tokio::main]
async fn main() -> io::Result<()> {
    let mut catalog = CatalogData::embedded().map_err(io::Error::other)?;
    match env::var("SAFEENROLL_CAPACITIES") {
        Ok(value) => {
            let capacities = serde_json::from_str::<BTreeMap<u32, u32>>(&value)
                .map_err(|error| io::Error::other(format!("SAFEENROLL_CAPACITIES: {error}")))?;
            for (group, capacity) in capacities {
                catalog = catalog
                    .with_capacity(group, capacity)
                    .map_err(io::Error::other)?;
            }
        }
        Err(env::VarError::NotPresent) => {}
        Err(error) => return Err(io::Error::other(error)),
    }
    let service = EnrollmentService::new(catalog)
        .ok_or_else(|| io::Error::other("El núcleo rechazó el catálogo de inicio."))?;
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 3000)).await?;
    println!("SafeEnroll · http://{}", listener.local_addr()?);
    axum::serve(listener, app(Arc::new(service))).await
}

fn app(service: Arc<EnrollmentService>) -> Router {
    Router::new()
        .route(
            "/",
            get(|| async { Html(include_str!("../web/index.html")) }),
        )
        .route(
            "/app.css",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "text/css; charset=utf-8")],
                    include_str!("../web/app.css"),
                )
            }),
        )
        .route(
            "/app.js",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
                    include_str!("../web/app.js"),
                )
            }),
        )
        .route("/healthz", get(|| async { "ok\n" }))
        .route("/api/catalog", get(list_catalog))
        .route("/api/students", get(list_students))
        .route("/api/students/{student}/enrollments", get(list_enrollments))
        .route("/api/enrollments", post(enroll))
        .route("/api/lab/run", post(run_lab))
        .with_state(service)
}

#[derive(Serialize)]
struct CatalogResponse<'a> {
    period: &'a str,
    source: &'a Source,
    capacity_origin: &'a str,
    groups: &'a [Group],
    availability: BTreeMap<u32, u32>,
}

async fn list_catalog(State(service): State<Arc<EnrollmentService>>) -> Result<Response, ApiError> {
    let reader = Arc::clone(&service);
    let snapshot = blocking(move || reader.catalog_snapshot()).await?;
    let availability = snapshot
        .groups
        .into_iter()
        .map(|item| (item.group, item.available))
        .collect();
    let data = &service.catalog;
    Ok(Json(CatalogResponse {
        period: &data.period,
        source: &data.source,
        capacity_origin: &data.capacity_origin,
        groups: &data.groups,
        availability,
    })
    .into_response())
}

async fn list_students(State(service): State<Arc<EnrollmentService>>) -> Response {
    Json(&service.catalog.student_codes).into_response()
}

#[derive(Serialize)]
struct EnrollmentId {
    student: String,
    period: String,
    workshop_id: u32,
}

#[derive(Serialize)]
struct Enrollment {
    id: EnrollmentId,
    group: u32,
}

async fn list_enrollments(
    State(service): State<Arc<EnrollmentService>>,
    Path(student): Path<String>,
) -> Result<Json<Vec<Enrollment>>, ApiError> {
    if !service.catalog.student_codes.contains(&student) {
        return Err(ApiError::new(
            StatusCode::NOT_FOUND,
            "El código no existe en el padrón ficticio.",
        ));
    }
    blocking(move || {
        let snapshot = service.student_snapshot(&student);
        snapshot
            .enrollments
            .into_iter()
            .map(|row| {
                let student = String::from_utf8(row.student).map_err(|_| {
                    ApiError::internal("El núcleo devolvió un código de estudiante ilegible.")
                })?;
                Ok(Enrollment {
                    id: EnrollmentId {
                        student,
                        period: service.catalog.period.clone(),
                        workshop_id: row.workshop_id,
                    },
                    group: row.group,
                })
            })
            .collect::<Result<Vec<_>, _>>()
            .map(Json)
    })
    .await?
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EnrollmentPayload {
    student: String,
    period: String,
    key: String,
    group: u32,
}

#[derive(Serialize)]
struct EnrollmentResponse {
    confirmed: bool,
    code: &'static str,
    message: &'static str,
    enrollment: Option<Enrollment>,
}

impl EnrollmentResponse {
    fn from_outcome(outcome: Outcome, student: String, period: String) -> Self {
        let (code, message) = match outcome {
            Outcome::Confirmed { group, workshop_id } => {
                return Self {
                    confirmed: true,
                    code: "confirmada",
                    message: "Matrícula confirmada.",
                    enrollment: Some(Enrollment {
                        id: EnrollmentId {
                            student,
                            period,
                            workshop_id,
                        },
                        group,
                    }),
                };
            }
            Outcome::KeyReused => (
                "clave_reutilizada",
                "Esta clave de reintento corresponde a otro grupo.",
            ),
            Outcome::UnknownStudent => (
                "estudiante_desconocido",
                "El código no existe en el padrón ficticio.",
            ),
            Outcome::UnknownPeriod => (
                "periodo_desconocido",
                "El período solicitado no está disponible.",
            ),
            Outcome::UnknownGroup => ("grupo_desconocido", "El grupo solicitado no existe."),
            Outcome::DisabledGroup => (
                "grupo_deshabilitado",
                "El grupo está deshabilitado para matrícula.",
            ),
            Outcome::DuplicateWorkshop => (
                "taller_ya_matriculado",
                "Ya tienes una matrícula para este taller en el período.",
            ),
            Outcome::ScheduleConflict => (
                "cruce_de_horario",
                "Una sesión se superpone con otra de tus matrículas.",
            ),
            Outcome::Full => ("sin_cupo", "El grupo ya no tiene cupos disponibles."),
        };
        Self {
            confirmed: false,
            code,
            message,
            enrollment: None,
        }
    }
}

async fn enroll(
    State(service): State<Arc<EnrollmentService>>,
    payload: Result<Json<EnrollmentPayload>, JsonRejection>,
) -> Result<Json<EnrollmentResponse>, ApiError> {
    let Json(request) = payload.map_err(ApiError::invalid_json)?;
    let outcome = blocking(move || {
        service
            .enroll(
                &request.student,
                &request.period,
                &request.key,
                request.group,
            )
            .map(|outcome| {
                EnrollmentResponse::from_outcome(outcome, request.student, request.period)
            })
    })
    .await?
    .ok_or_else(|| ApiError::new(StatusCode::BAD_REQUEST, "La clave de matrícula está vacía."))?;
    Ok(Json(outcome))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LabPayload {
    scenario: String,
    requests: Option<usize>,
}

async fn run_lab(
    payload: Result<Json<LabPayload>, JsonRejection>,
) -> Result<Json<lab::LabReport>, ApiError> {
    let Json(request) = payload.map_err(ApiError::invalid_json)?;
    let report = lab::run(&request.scenario, request.requests, EnrollmentService::new)
        .await
        .map_err(|error| match error {
            lab::LabError::InvalidInput(message) => ApiError::new(StatusCode::BAD_REQUEST, message),
            error => ApiError::internal(error),
        })?;
    Ok(Json(report))
}

async fn blocking<T: Send + 'static>(
    operation: impl FnOnce() -> T + Send + 'static,
) -> Result<T, ApiError> {
    spawn_blocking(operation).await.map_err(ApiError::internal)
}

#[derive(Debug)]
struct ApiError {
    status: StatusCode,
    message: &'static str,
}

impl ApiError {
    fn new(status: StatusCode, message: &'static str) -> Self {
        Self { status, message }
    }

    fn invalid_json(error: JsonRejection) -> Self {
        Self::new(
            error.status(),
            "El cuerpo de la solicitud JSON es inválido.",
        )
    }

    fn internal(error: impl std::fmt::Display) -> Self {
        eprintln!("SafeEnroll: {error}");
        Self::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "No se pudo completar la operación.",
        )
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (
            self.status,
            Json(serde_json::json!({ "message": self.message })),
        )
            .into_response()
    }
}

#[cfg(test)]
mod tests {
    use axum::{
        body::{Body, to_bytes},
        http::{Method, Request},
    };
    use serde_json::{Value, json};
    use tower::ServiceExt;

    use super::*;

    fn test_app() -> Router {
        app(Arc::new(
            EnrollmentService::new(CatalogData::embedded().unwrap()).unwrap(),
        ))
    }

    async fn json_request(
        router: &Router,
        method: Method,
        path: &str,
        data: Option<Value>,
    ) -> (StatusCode, Value) {
        let mut request = Request::builder().method(method).uri(path);
        let body = if let Some(data) = data {
            request = request.header(header::CONTENT_TYPE, "application/json");
            Body::from(data.to_string())
        } else {
            Body::empty()
        };
        let response = router
            .clone()
            .oneshot(request.body(body).unwrap())
            .await
            .unwrap();
        let status = response.status();
        let body = to_bytes(response.into_body(), 1_048_576).await.unwrap();
        (status, serde_json::from_slice(&body).unwrap())
    }

    fn enrollment(student: &str, group: u32, key: &str) -> Value {
        json!({ "student": student, "period": "2026-III", "key": key, "group": group })
    }

    #[tokio::test]
    async fn demo_shell_serves_its_html_stylesheet_and_script() {
        let router = test_app();
        for (path, content_type, expected) in [
            ("/", "text/html", "id=\"lab-form\""),
            ("/app.css", "text/css", ".group"),
            ("/app.js", "text/javascript", "/api/lab/run"),
        ] {
            let response = router
                .clone()
                .oneshot(Request::builder().uri(path).body(Body::empty()).unwrap())
                .await
                .unwrap();
            assert_eq!(response.status(), StatusCode::OK);
            assert!(
                response.headers()[header::CONTENT_TYPE]
                    .to_str()
                    .unwrap()
                    .starts_with(content_type)
            );
            let body = to_bytes(response.into_body(), 1_048_576).await.unwrap();
            assert!(std::str::from_utf8(&body).unwrap().contains(expected));
        }
    }

    #[tokio::test]
    async fn enrollment_retry_conflict_and_snapshot_use_the_same_store() {
        let router = test_app();
        let data = enrollment("DEMO-0001", 1, "retry");
        let (status, first) = json_request(
            &router,
            Method::POST,
            "/api/enrollments",
            Some(data.clone()),
        )
        .await;
        let (_, replay) = json_request(&router, Method::POST, "/api/enrollments", Some(data)).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(first["confirmed"], true);
        assert_eq!(first, replay);

        let (_, conflict) = json_request(
            &router,
            Method::POST,
            "/api/enrollments",
            Some(enrollment("DEMO-0001", 2, "retry")),
        )
        .await;
        assert_eq!(conflict["code"], "clave_reutilizada");
        let (_, enrollments) = json_request(
            &router,
            Method::GET,
            "/api/students/DEMO-0001/enrollments",
            None,
        )
        .await;
        assert_eq!(enrollments, json!([first["enrollment"]]));
        let (_, catalog) = json_request(&router, Method::GET, "/api/catalog", None).await;
        assert_eq!(catalog["availability"]["1"], 29);
    }

    #[tokio::test]
    async fn malformed_requests_never_reach_idempotency_and_disabled_group_is_rejected() {
        let router = test_app();
        let mut invalid = enrollment("DEMO-0001", 281, "observed");
        invalid["extra"] = json!(true);
        let (status, _) =
            json_request(&router, Method::POST, "/api/enrollments", Some(invalid)).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        let (_, valid) = json_request(
            &router,
            Method::POST,
            "/api/enrollments",
            Some(enrollment("DEMO-0001", 1, "observed")),
        )
        .await;
        assert_eq!(valid["confirmed"], true);
        let (_, disabled) = json_request(
            &router,
            Method::POST,
            "/api/enrollments",
            Some(enrollment("DEMO-0001", 281, "disabled")),
        )
        .await;
        assert_eq!(disabled["code"], "grupo_deshabilitado");
    }

    #[tokio::test]
    async fn lab_compares_the_last_seat_without_changing_live_enrollments() {
        let router = test_app();
        let (status, report) = json_request(
            &router,
            Method::POST,
            "/api/lab/run",
            Some(json!({ "scenario": "last-seat" })),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(report["protected"]["accepted"], 1);
        assert_eq!(report["protected"]["final_occupied"], 2);
        assert_eq!(report["protected"]["violations"], json!([]));
        assert_eq!(report["reference"]["accepted"], 2);
        assert_eq!(report["reference"]["final_available"], -1);
        let (_, catalog) = json_request(&router, Method::GET, "/api/catalog", None).await;
        assert_eq!(catalog["availability"]["1"], 30);
    }

    #[tokio::test]
    async fn lab_distinguishes_incompatible_groups_adjacent_sessions_and_retries() {
        let router = test_app();
        for (scenario, accepted, occupied) in [
            ("duplicate", 1, 1),
            ("same-workshop", 1, 1),
            ("overlap", 1, 1),
            ("adjacent", 2, 2),
            ("idempotent", 2, 1),
        ] {
            let (status, report) = json_request(
                &router,
                Method::POST,
                "/api/lab/run",
                Some(json!({ "scenario": scenario })),
            )
            .await;
            assert_eq!(status, StatusCode::OK, "{scenario}");
            assert_eq!(report["protected"]["accepted"], accepted, "{scenario}");
            assert_eq!(
                report["protected"]["final_occupied"], occupied,
                "{scenario}"
            );
            assert_eq!(report["protected"]["violations"], json!([]), "{scenario}");
        }
    }
}
