use anyhow::{anyhow, Result};
use chrono::Utc;
use evo_core::{Score, ScoreBreakdown};
use serde::Deserialize;
use std::path::Path;
use uuid::Uuid;

#[derive(Debug, Deserialize)]
struct ScoreInput {
    id: String,
    total: f32,
    #[serde(default)]
    breakdown: Vec<ScoreBreakdownInput>,
    #[serde(default)]
    reasoning: String,
}

#[derive(Debug, Deserialize)]
struct ScoreBreakdownInput {
    criterion: String,
    points: f32,
}

pub async fn run(db: &Path, input: &Path) -> Result<()> {
    let store = super::open_store(db).await?;
    let goal = super::require_active_goal(&store).await?;

    let raw = tokio::fs::read_to_string(input).await?;
    let scores: Vec<ScoreInput> = serde_json::from_str(&raw)?;
    if scores.is_empty() {
        return Err(anyhow!("score file contains no entries"));
    }

    let max_pts = goal.max_total_points();
    let now = Utc::now();
    let mut applied = 0;
    for s in scores {
        let id = Uuid::parse_str(&s.id)?;
        if s.total < 0.0 || s.total > max_pts {
            return Err(anyhow!(
                "score {} for {} is outside [0, {}]",
                s.total,
                id,
                max_pts
            ));
        }
        let breakdown = s
            .breakdown
            .into_iter()
            .map(|b| ScoreBreakdown {
                criterion: b.criterion,
                points: b.points,
            })
            .collect();
        let score = Score {
            total: s.total,
            breakdown,
            reasoning: s.reasoning,
            scored_at: now,
        };
        store.insert_score(id, &score).await?;
        applied += 1;
    }
    println!(
        "{}",
        serde_json::to_string_pretty(&serde_json::json!({ "applied": applied }))?
    );
    Ok(())
}
