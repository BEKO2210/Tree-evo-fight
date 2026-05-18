use anyhow::Result;
use axum::{
    extract::{Path as AxPath, State},
    http::StatusCode,
    response::{
        sse::{Event, KeepAlive, Sse},
        IntoResponse, Json, Response,
    },
    routing::get,
    Router,
};
use evo_core::GenomeStatus;
use evo_store::Store;
use futures::stream::{self, Stream};
use serde::Serialize;
use std::convert::Infallible;
use std::path::PathBuf;
use std::time::Duration;
use tower_http::services::ServeDir;
use uuid::Uuid;

#[derive(Clone)]
struct AppState {
    store: Store,
}

pub async fn serve(store: Store, port: u16) -> Result<()> {
    let state = AppState { store };

    let static_dir = locate_static_dir();
    let serve_static = ServeDir::new(static_dir.clone()).append_index_html_on_directories(true);

    let app = Router::new()
        .route("/api/state", get(api_state))
        .route("/api/lineage", get(api_lineage))
        .route("/api/eras", get(api_eras))
        .route("/api/genome/:id", get(api_genome))
        .route("/api/events", get(api_events_sse))
        .fallback_service(serve_static)
        .with_state(state);

    let addr = std::net::SocketAddr::from(([127, 0, 0, 1], port));
    tracing::info!("dashboard listening on http://{}  (static: {})", addr, static_dir.display());
    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app.into_make_service()).await?;
    Ok(())
}

fn locate_static_dir() -> PathBuf {
    for candidate in [
        std::env::var("EVO_DASHBOARD_STATIC").ok().map(PathBuf::from),
        Some(PathBuf::from("dashboard/static")),
        Some(PathBuf::from("../../dashboard/static")),
    ]
    .into_iter()
    .flatten()
    {
        if candidate.is_dir() {
            return candidate;
        }
    }
    PathBuf::from("dashboard/static")
}

async fn err_response(e: anyhow::Error) -> Response {
    (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response()
}

#[derive(Serialize)]
struct ApiState {
    goal: Option<evo_core::Goal>,
    era: Option<evo_core::Era>,
    rubric_max_points: f32,
    current_generation: u32,
    population_size: usize,
    top: Vec<TopEntry>,
    score_history: Vec<f32>,
    stagnation: String,
    lessons: Vec<String>,
    hall_of_fame: Vec<evo_store::HallEntry>,
}

#[derive(Serialize)]
struct TopEntry {
    id: Uuid,
    text: String,
    origin: String,
    generation: u32,
    status: String,
    score: Option<f32>,
}

async fn api_state(State(s): State<AppState>) -> Response {
    match build_state(&s).await {
        Ok(v) => Json(v).into_response(),
        Err(e) => err_response(e).await,
    }
}

async fn build_state(s: &AppState) -> Result<ApiState> {
    let Some(goal_id) = s.store.active_goal_id().await? else {
        return Ok(ApiState {
            goal: None,
            era: None,
            rubric_max_points: 0.0,
            current_generation: 0,
            population_size: 0,
            top: Vec::new(),
            score_history: Vec::new(),
            stagnation: "no_goal".into(),
            lessons: Vec::new(),
            hall_of_fame: Vec::new(),
        });
    };
    let goal = s.store.get_goal(goal_id).await?.ok_or_else(|| anyhow::anyhow!("goal missing"))?;
    let Some(era_id) = s.store.active_era_id().await? else {
        return Ok(ApiState {
            rubric_max_points: goal.max_total_points(),
            goal: Some(goal),
            era: None,
            current_generation: 0,
            population_size: 0,
            top: Vec::new(),
            score_history: Vec::new(),
            stagnation: "no_era".into(),
            lessons: Vec::new(),
            hall_of_fame: Vec::new(),
        });
    };
    let era = s.store.get_era(era_id).await?.ok_or_else(|| anyhow::anyhow!("era missing"))?;
    let mut all = s.store.list_genomes_for_era(era.id).await?;
    all.sort_by(|a, b| {
        b.total_score()
            .unwrap_or(f32::MIN)
            .partial_cmp(&a.total_score().unwrap_or(f32::MIN))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let top: Vec<TopEntry> = all
        .iter()
        .filter(|g| g.status == GenomeStatus::Scored
            || g.status == GenomeStatus::Survived
            || g.status == GenomeStatus::Eliminated)
        .take(10)
        .map(|g| TopEntry {
            id: g.id,
            text: g.text.clone(),
            origin: g.origin.as_str().to_string(),
            generation: g.generation,
            status: g.status.as_str().to_string(),
            score: g.total_score(),
        })
        .collect();
    let lessons = s.store.list_lessons(goal.id, 10).await?;
    let hall = s.store.list_hall(goal.id).await?;
    let stagnation = format!("{:?}", era.check_stagnation());
    let history = era.best_score_history.clone();

    Ok(ApiState {
        rubric_max_points: goal.max_total_points(),
        goal: Some(goal),
        current_generation: era.current_generation,
        population_size: era.population_size,
        era: Some(era),
        top,
        score_history: history,
        stagnation,
        lessons,
        hall_of_fame: hall,
    })
}

#[derive(Serialize)]
struct LineageNode {
    id: Uuid,
    generation: u32,
    parents: Vec<Uuid>,
    score: Option<f32>,
    status: String,
}

async fn api_lineage(State(s): State<AppState>) -> Response {
    match build_lineage(&s).await {
        Ok(v) => Json(v).into_response(),
        Err(e) => err_response(e).await,
    }
}

async fn build_lineage(s: &AppState) -> Result<Vec<LineageNode>> {
    let Some(era_id) = s.store.active_era_id().await? else {
        return Ok(Vec::new());
    };
    let all = s.store.list_genomes_for_era(era_id).await?;
    Ok(all
        .into_iter()
        .map(|g| {
            let score = g.total_score();
            LineageNode {
                id: g.id,
                generation: g.generation,
                parents: g.parents,
                score,
                status: g.status.as_str().to_string(),
            }
        })
        .collect())
}

async fn api_eras(State(s): State<AppState>) -> Response {
    match (async {
        let Some(goal_id) = s.store.active_goal_id().await? else {
            return Ok::<_, anyhow::Error>(Vec::new());
        };
        s.store.list_eras(goal_id).await
    })
    .await
    {
        Ok(v) => Json(v).into_response(),
        Err(e) => err_response(e).await,
    }
}

async fn api_genome(
    State(s): State<AppState>,
    AxPath(id): AxPath<String>,
) -> Response {
    match (async {
        let id = Uuid::parse_str(&id)?;
        let Some(era_id) = s.store.active_era_id().await? else {
            return Ok::<_, anyhow::Error>(None);
        };
        let all = s.store.list_genomes_for_era(era_id).await?;
        Ok(all.into_iter().find(|g| g.id == id))
    })
    .await
    {
        Ok(v) => Json(v).into_response(),
        Err(e) => err_response(e).await,
    }
}

async fn api_events_sse(
    State(s): State<AppState>,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let store = s.store.clone();
    let stream = stream::unfold(-1i64, move |last_id| {
        let store = store.clone();
        async move {
            tokio::time::sleep(Duration::from_secs(2)).await;
            let evts = store.recent_events(last_id, 50).await.unwrap_or_default();
            let new_last = evts.last().map(|e| e.id).unwrap_or(last_id);
            let payload = serde_json::to_string(&serde_json::json!({
                "since": last_id,
                "events": evts,
            }))
            .unwrap_or_else(|_| "{}".to_string());
            Some((Ok::<Event, Infallible>(Event::default().data(payload)), new_last))
        }
    });
    Sse::new(stream).keep_alive(KeepAlive::new().interval(Duration::from_secs(15)))
}
