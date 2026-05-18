use anyhow::{anyhow, Context, Result};
use chrono::{DateTime, Utc};
use evo_core::{
    Era, EraStatus, GenomeStatus, Goal, Origin, PromptGenome, Score, ScoreBreakdown, ScoringMode,
};
use serde_json::Value as JsonValue;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use sqlx::{Row, SqlitePool};
use std::path::Path;
use std::str::FromStr;
use uuid::Uuid;

const SETTING_ACTIVE_GOAL: &str = "active_goal_id";
const SETTING_ACTIVE_ERA: &str = "active_era_id";

#[derive(Clone)]
pub struct Store {
    pool: SqlitePool,
}

impl Store {
    pub async fn open(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).ok();
        }
        let url = format!("sqlite://{}", path.display());
        let opts = SqliteConnectOptions::from_str(&url)?
            .create_if_missing(true)
            .journal_mode(sqlx::sqlite::SqliteJournalMode::Wal)
            .foreign_keys(true);
        let pool = SqlitePoolOptions::new()
            .max_connections(8)
            .connect_with(opts)
            .await
            .with_context(|| format!("opening sqlite at {}", path.display()))?;

        sqlx::migrate!("./migrations")
            .run(&pool)
            .await
            .context("running migrations")?;

        Ok(Self { pool })
    }

    pub fn pool(&self) -> &SqlitePool {
        &self.pool
    }

    // ---------- settings ----------

    pub async fn set_setting(&self, key: &str, value: &str) -> Result<()> {
        sqlx::query("INSERT INTO settings (key, value) VALUES (?, ?) ON CONFLICT(key) DO UPDATE SET value=excluded.value")
            .bind(key)
            .bind(value)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn get_setting(&self, key: &str) -> Result<Option<String>> {
        let row = sqlx::query("SELECT value FROM settings WHERE key = ?")
            .bind(key)
            .fetch_optional(&self.pool)
            .await?;
        Ok(row.map(|r| r.get::<String, _>("value")))
    }

    pub async fn set_active_goal(&self, id: Uuid) -> Result<()> {
        self.set_setting(SETTING_ACTIVE_GOAL, &id.to_string()).await
    }
    pub async fn active_goal_id(&self) -> Result<Option<Uuid>> {
        match self.get_setting(SETTING_ACTIVE_GOAL).await? {
            Some(s) => Ok(Some(Uuid::parse_str(&s)?)),
            None => Ok(None),
        }
    }
    pub async fn set_active_era(&self, id: Uuid) -> Result<()> {
        self.set_setting(SETTING_ACTIVE_ERA, &id.to_string()).await
    }
    pub async fn active_era_id(&self) -> Result<Option<Uuid>> {
        match self.get_setting(SETTING_ACTIVE_ERA).await? {
            Some(s) => Ok(Some(Uuid::parse_str(&s)?)),
            None => Ok(None),
        }
    }

    // ---------- goals ----------

    pub async fn insert_goal(&self, goal: &Goal) -> Result<()> {
        let rubric = serde_json::to_string(&goal.rubric)?;
        sqlx::query(
            "INSERT INTO goals (id, statement, scoring_mode, rubric_json, created_at) VALUES (?, ?, ?, ?, ?)",
        )
        .bind(goal.id.to_string())
        .bind(&goal.statement)
        .bind(goal.scoring_mode.as_str())
        .bind(rubric)
        .bind(goal.created_at.to_rfc3339())
        .execute(&self.pool)
        .await?;
        self.push_event("goal_created", &serde_json::json!({ "id": goal.id })).await?;
        Ok(())
    }

    pub async fn get_goal(&self, id: Uuid) -> Result<Option<Goal>> {
        let row = sqlx::query(
            "SELECT id, statement, scoring_mode, rubric_json, created_at FROM goals WHERE id = ?",
        )
        .bind(id.to_string())
        .fetch_optional(&self.pool)
        .await?;
        let Some(row) = row else { return Ok(None) };
        Ok(Some(row_to_goal(&row)?))
    }

    // ---------- eras ----------

    pub async fn insert_era(&self, era: &Era) -> Result<()> {
        let history = serde_json::to_string(&era.best_score_history)?;
        sqlx::query(
            "INSERT INTO eras (id, goal_id, number, current_generation, population_size,
                survival_rate, max_generations, stagnation_window, stagnation_epsilon,
                best_score_history_json, status, started_at, ended_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(era.id.to_string())
        .bind(era.goal_id.to_string())
        .bind(era.number as i64)
        .bind(era.current_generation as i64)
        .bind(era.population_size as i64)
        .bind(era.survival_rate as f64)
        .bind(era.max_generations as i64)
        .bind(era.stagnation_window as i64)
        .bind(era.stagnation_epsilon as f64)
        .bind(history)
        .bind(era.status.as_str())
        .bind(era.started_at.to_rfc3339())
        .bind(era.ended_at.map(|t| t.to_rfc3339()))
        .execute(&self.pool)
        .await?;
        self.push_event("era_started", &serde_json::json!({ "id": era.id, "number": era.number })).await?;
        Ok(())
    }

    pub async fn get_era(&self, id: Uuid) -> Result<Option<Era>> {
        let row = sqlx::query(
            "SELECT id, goal_id, number, current_generation, population_size, survival_rate,
                    max_generations, stagnation_window, stagnation_epsilon,
                    best_score_history_json, status, started_at, ended_at
             FROM eras WHERE id = ?",
        )
        .bind(id.to_string())
        .fetch_optional(&self.pool)
        .await?;
        let Some(row) = row else { return Ok(None) };
        Ok(Some(row_to_era(&row)?))
    }

    pub async fn update_era(&self, era: &Era) -> Result<()> {
        let history = serde_json::to_string(&era.best_score_history)?;
        sqlx::query(
            "UPDATE eras SET current_generation=?, best_score_history_json=?, status=?, ended_at=? WHERE id=?",
        )
        .bind(era.current_generation as i64)
        .bind(history)
        .bind(era.status.as_str())
        .bind(era.ended_at.map(|t| t.to_rfc3339()))
        .bind(era.id.to_string())
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn list_eras(&self, goal_id: Uuid) -> Result<Vec<Era>> {
        let rows = sqlx::query(
            "SELECT id, goal_id, number, current_generation, population_size, survival_rate,
                    max_generations, stagnation_window, stagnation_epsilon,
                    best_score_history_json, status, started_at, ended_at
             FROM eras WHERE goal_id = ? ORDER BY number ASC",
        )
        .bind(goal_id.to_string())
        .fetch_all(&self.pool)
        .await?;
        rows.iter().map(row_to_era).collect()
    }

    // ---------- genomes ----------

    pub async fn insert_genome(&self, g: &PromptGenome) -> Result<()> {
        let parents = serde_json::to_string(&g.parents)?;
        sqlx::query(
            "INSERT INTO genomes (id, goal_id, era, generation, parents_json, text, origin, status, created_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(g.id.to_string())
        .bind(g.goal_id.to_string())
        .bind(g.era as i64)
        .bind(g.generation as i64)
        .bind(parents)
        .bind(&g.text)
        .bind(g.origin.as_str())
        .bind(g.status.as_str())
        .bind(g.created_at.to_rfc3339())
        .execute(&self.pool)
        .await?;
        self.push_event("genome_added", &serde_json::json!({ "id": g.id, "era": g.era, "generation": g.generation })).await?;
        Ok(())
    }

    pub async fn list_genomes_for_era(&self, era_id: Uuid) -> Result<Vec<PromptGenome>> {
        let era = self
            .get_era(era_id)
            .await?
            .ok_or_else(|| anyhow!("era not found"))?;
        let rows = sqlx::query(
            "SELECT g.id, g.goal_id, g.era, g.generation, g.parents_json, g.text, g.origin, g.status, g.created_at,
                    s.total, s.breakdown_json, s.reasoning, s.scored_at
             FROM genomes g LEFT JOIN scores s ON s.genome_id = g.id
             WHERE g.goal_id = ? AND g.era = ?
             ORDER BY g.generation ASC, g.created_at ASC",
        )
        .bind(era.goal_id.to_string())
        .bind(era.number as i64)
        .fetch_all(&self.pool)
        .await?;
        rows.iter().map(row_to_genome).collect()
    }

    pub async fn list_genomes_current_generation(&self, era_id: Uuid) -> Result<Vec<PromptGenome>> {
        let era = self
            .get_era(era_id)
            .await?
            .ok_or_else(|| anyhow!("era not found"))?;
        let rows = sqlx::query(
            "SELECT g.id, g.goal_id, g.era, g.generation, g.parents_json, g.text, g.origin, g.status, g.created_at,
                    s.total, s.breakdown_json, s.reasoning, s.scored_at
             FROM genomes g LEFT JOIN scores s ON s.genome_id = g.id
             WHERE g.goal_id = ? AND g.era = ? AND g.generation = ?
             ORDER BY g.created_at ASC",
        )
        .bind(era.goal_id.to_string())
        .bind(era.number as i64)
        .bind(era.current_generation as i64)
        .fetch_all(&self.pool)
        .await?;
        rows.iter().map(row_to_genome).collect()
    }

    pub async fn update_genome_status(&self, id: Uuid, status: GenomeStatus) -> Result<()> {
        sqlx::query("UPDATE genomes SET status = ? WHERE id = ?")
            .bind(status.as_str())
            .bind(id.to_string())
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn insert_score(&self, genome_id: Uuid, score: &Score) -> Result<()> {
        let breakdown = serde_json::to_string(&score.breakdown)?;
        sqlx::query(
            "INSERT INTO scores (genome_id, total, breakdown_json, reasoning, scored_at)
             VALUES (?, ?, ?, ?, ?)
             ON CONFLICT(genome_id) DO UPDATE SET
               total=excluded.total,
               breakdown_json=excluded.breakdown_json,
               reasoning=excluded.reasoning,
               scored_at=excluded.scored_at",
        )
        .bind(genome_id.to_string())
        .bind(score.total as f64)
        .bind(breakdown)
        .bind(&score.reasoning)
        .bind(score.scored_at.to_rfc3339())
        .execute(&self.pool)
        .await?;
        sqlx::query("UPDATE genomes SET status = 'scored' WHERE id = ? AND status = 'pending'")
            .bind(genome_id.to_string())
            .execute(&self.pool)
            .await?;
        self.push_event("genome_scored", &serde_json::json!({ "id": genome_id, "total": score.total })).await?;
        Ok(())
    }

    // ---------- lessons / hall of fame ----------

    pub async fn insert_lesson(&self, era_id: Uuid, goal_id: Uuid, text: &str) -> Result<()> {
        let id = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO lessons (id, era_id, goal_id, text, created_at) VALUES (?, ?, ?, ?, ?)",
        )
        .bind(id.to_string())
        .bind(era_id.to_string())
        .bind(goal_id.to_string())
        .bind(text)
        .bind(Utc::now().to_rfc3339())
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn list_lessons(&self, goal_id: Uuid, limit: i64) -> Result<Vec<String>> {
        let rows = sqlx::query(
            "SELECT text FROM lessons WHERE goal_id = ? ORDER BY created_at DESC LIMIT ?",
        )
        .bind(goal_id.to_string())
        .bind(limit)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows.iter().map(|r| r.get::<String, _>("text")).collect())
    }

    pub async fn add_to_hall(
        &self,
        original_genome_id: Uuid,
        goal_id: Uuid,
        era_when_added: u32,
        text: &str,
        best_score: f32,
    ) -> Result<()> {
        let id = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO ancestor_hall (id, original_genome_id, goal_id, era_when_added, text, best_score, added_at)
             VALUES (?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(id.to_string())
        .bind(original_genome_id.to_string())
        .bind(goal_id.to_string())
        .bind(era_when_added as i64)
        .bind(text)
        .bind(best_score as f64)
        .bind(Utc::now().to_rfc3339())
        .execute(&self.pool)
        .await?;
        self.push_event("hall_added", &serde_json::json!({ "genome_id": original_genome_id, "score": best_score })).await?;
        Ok(())
    }

    pub async fn list_hall(&self, goal_id: Uuid) -> Result<Vec<HallEntry>> {
        let rows = sqlx::query(
            "SELECT id, original_genome_id, era_when_added, text, best_score, added_at
             FROM ancestor_hall WHERE goal_id = ? ORDER BY best_score DESC",
        )
        .bind(goal_id.to_string())
        .fetch_all(&self.pool)
        .await?;
        rows.iter()
            .map(|r| {
                Ok(HallEntry {
                    id: Uuid::parse_str(&r.get::<String, _>("id"))?,
                    original_genome_id: Uuid::parse_str(&r.get::<String, _>("original_genome_id"))?,
                    era_when_added: r.get::<i64, _>("era_when_added") as u32,
                    text: r.get("text"),
                    best_score: r.get::<f64, _>("best_score") as f32,
                    added_at: parse_dt(&r.get::<String, _>("added_at"))?,
                })
            })
            .collect()
    }

    // ---------- events (for dashboard SSE) ----------

    pub async fn push_event(&self, kind: &str, payload: &JsonValue) -> Result<()> {
        sqlx::query("INSERT INTO events (kind, payload, created_at) VALUES (?, ?, ?)")
            .bind(kind)
            .bind(payload.to_string())
            .bind(Utc::now().to_rfc3339())
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn recent_events(&self, since_id: i64, limit: i64) -> Result<Vec<EventRow>> {
        let rows = sqlx::query(
            "SELECT id, kind, payload, created_at FROM events WHERE id > ? ORDER BY id ASC LIMIT ?",
        )
        .bind(since_id)
        .bind(limit)
        .fetch_all(&self.pool)
        .await?;
        rows.iter()
            .map(|r| {
                Ok(EventRow {
                    id: r.get::<i64, _>("id"),
                    kind: r.get("kind"),
                    payload: serde_json::from_str(&r.get::<String, _>("payload"))?,
                    created_at: parse_dt(&r.get::<String, _>("created_at"))?,
                })
            })
            .collect()
    }
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct HallEntry {
    pub id: Uuid,
    pub original_genome_id: Uuid,
    pub era_when_added: u32,
    pub text: String,
    pub best_score: f32,
    pub added_at: DateTime<Utc>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct EventRow {
    pub id: i64,
    pub kind: String,
    pub payload: JsonValue,
    pub created_at: DateTime<Utc>,
}

// ---------- row mappers ----------

fn parse_dt(s: &str) -> Result<DateTime<Utc>> {
    Ok(DateTime::parse_from_rfc3339(s)?.with_timezone(&Utc))
}

fn parse_dt_opt(s: Option<String>) -> Result<Option<DateTime<Utc>>> {
    match s {
        Some(v) => Ok(Some(parse_dt(&v)?)),
        None => Ok(None),
    }
}

fn row_to_goal(row: &sqlx::sqlite::SqliteRow) -> Result<Goal> {
    let rubric: Vec<evo_core::RubricCriterion> =
        serde_json::from_str(&row.get::<String, _>("rubric_json"))?;
    let mode = ScoringMode::parse(&row.get::<String, _>("scoring_mode"))
        .ok_or_else(|| anyhow!("invalid scoring_mode"))?;
    Ok(Goal {
        id: Uuid::parse_str(&row.get::<String, _>("id"))?,
        statement: row.get("statement"),
        scoring_mode: mode,
        rubric,
        created_at: parse_dt(&row.get::<String, _>("created_at"))?,
    })
}

fn row_to_era(row: &sqlx::sqlite::SqliteRow) -> Result<Era> {
    let history: Vec<f32> = serde_json::from_str(&row.get::<String, _>("best_score_history_json"))?;
    let status = EraStatus::parse(&row.get::<String, _>("status"))
        .ok_or_else(|| anyhow!("invalid era status"))?;
    let ended_at_raw: Option<String> = row.try_get("ended_at")?;
    Ok(Era {
        id: Uuid::parse_str(&row.get::<String, _>("id"))?,
        goal_id: Uuid::parse_str(&row.get::<String, _>("goal_id"))?,
        number: row.get::<i64, _>("number") as u32,
        current_generation: row.get::<i64, _>("current_generation") as u32,
        population_size: row.get::<i64, _>("population_size") as usize,
        survival_rate: row.get::<f64, _>("survival_rate") as f32,
        max_generations: row.get::<i64, _>("max_generations") as u32,
        stagnation_window: row.get::<i64, _>("stagnation_window") as u32,
        stagnation_epsilon: row.get::<f64, _>("stagnation_epsilon") as f32,
        best_score_history: history,
        status,
        started_at: parse_dt(&row.get::<String, _>("started_at"))?,
        ended_at: parse_dt_opt(ended_at_raw.filter(|s| !s.is_empty()))?,
    })
}

fn row_to_genome(row: &sqlx::sqlite::SqliteRow) -> Result<PromptGenome> {
    let parents_raw: String = row.get("parents_json");
    let parents: Vec<Uuid> = serde_json::from_str(&parents_raw)?;
    let origin = Origin::parse(&row.get::<String, _>("origin"))
        .ok_or_else(|| anyhow!("invalid origin"))?;
    let status = GenomeStatus::parse(&row.get::<String, _>("status"))
        .ok_or_else(|| anyhow!("invalid status"))?;

    let score = match row.try_get::<Option<f64>, _>("total")? {
        Some(total) => {
            let breakdown: Vec<ScoreBreakdown> =
                serde_json::from_str(&row.get::<String, _>("breakdown_json"))?;
            Some(Score {
                total: total as f32,
                breakdown,
                reasoning: row.get("reasoning"),
                scored_at: parse_dt(&row.get::<String, _>("scored_at"))?,
            })
        }
        None => None,
    };

    Ok(PromptGenome {
        id: Uuid::parse_str(&row.get::<String, _>("id"))?,
        goal_id: Uuid::parse_str(&row.get::<String, _>("goal_id"))?,
        era: row.get::<i64, _>("era") as u32,
        generation: row.get::<i64, _>("generation") as u32,
        parents,
        text: row.get("text"),
        origin,
        score,
        status,
        created_at: parse_dt(&row.get::<String, _>("created_at"))?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use evo_core::{Origin, RubricCriterion, ScoringMode};

    async fn tmp_store() -> Store {
        let dir = tempfile_dir();
        let path = dir.join("test.sqlite");
        Store::open(&path).await.expect("open")
    }

    fn tempfile_dir() -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("evo-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[tokio::test]
    async fn round_trip_goal_era_genome_score() {
        let store = tmp_store().await;

        let goal = Goal::new(
            "Test goal",
            ScoringMode::Heuristic,
            vec![RubricCriterion::new("clarity", "is it clear", 10)],
        );
        store.insert_goal(&goal).await.unwrap();
        store.set_active_goal(goal.id).await.unwrap();
        assert_eq!(store.active_goal_id().await.unwrap(), Some(goal.id));

        let era = Era::new(goal.id, 1, 4);
        store.insert_era(&era).await.unwrap();
        store.set_active_era(era.id).await.unwrap();

        let g = PromptGenome::new(goal.id, era.number, 0, "hello", Origin::Seed, vec![]);
        store.insert_genome(&g).await.unwrap();

        let pop = store.list_genomes_current_generation(era.id).await.unwrap();
        assert_eq!(pop.len(), 1);
        assert!(pop[0].score.is_none());

        let score = Score {
            total: 7.5,
            breakdown: vec![ScoreBreakdown {
                criterion: "clarity".into(),
                points: 7.5,
            }],
            reasoning: "good".into(),
            scored_at: Utc::now(),
        };
        store.insert_score(g.id, &score).await.unwrap();

        let pop = store.list_genomes_current_generation(era.id).await.unwrap();
        assert_eq!(pop[0].status, GenomeStatus::Scored);
        assert_eq!(pop[0].score.as_ref().unwrap().total, 7.5);
    }
}
