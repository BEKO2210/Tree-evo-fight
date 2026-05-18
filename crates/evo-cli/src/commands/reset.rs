use anyhow::Result;
use chrono::Utc;
use clap::Subcommand;
use evo_core::{Era, EraStatus, GenomeStatus, PromptGenome};
use serde::Deserialize;
use std::path::{Path, PathBuf};

#[derive(Subcommand)]
pub enum ResetAction {
    /// Phase 1: close the current era, snapshot top/bottom for lessons-extraction by Claude.
    Prepare,
    /// Phase 2: write the lessons + seed a new era with a fresh population.
    Commit {
        /// JSON file: ["lesson 1", "lesson 2", ...]
        #[arg(long)]
        lessons: PathBuf,
        /// JSON file with new prompts (same format as generation-new --input).
        #[arg(long)]
        new_genomes: PathBuf,
    },
}

pub async fn run(db: &Path, action: ResetAction) -> Result<()> {
    let store = super::open_store(db).await?;
    let goal = super::require_active_goal(&store).await?;

    match action {
        ResetAction::Prepare => {
            let mut era = super::require_active_era(&store).await?;
            let all = store.list_genomes_for_era(era.id).await?;

            let mut scored: Vec<&PromptGenome> = all
                .iter()
                .filter(|g| g.score.is_some())
                .collect();
            scored.sort_by(|a, b| {
                b.total_score().unwrap_or(f32::MIN)
                    .partial_cmp(&a.total_score().unwrap_or(f32::MIN))
                    .unwrap_or(std::cmp::Ordering::Equal)
            });

            let top: Vec<&PromptGenome> = scored.iter().take(3).cloned().collect();
            let bottom: Vec<&PromptGenome> = scored.iter().rev().take(3).cloned().collect();

            for g in &top {
                store
                    .add_to_hall(g.id, goal.id, era.number, &g.text, g.total_score().unwrap_or(0.0))
                    .await?;
            }

            era.status = EraStatus::Closed;
            era.ended_at = Some(Utc::now());
            store.update_era(&era).await?;

            println!(
                "{}",
                serde_json::to_string_pretty(&serde_json::json!({
                    "closed_era": era.number,
                    "added_to_hall": top.iter().map(|g| g.id).collect::<Vec<_>>(),
                    "top_for_lessons": top,
                    "bottom_for_lessons": bottom,
                    "next_step": "Claude should now (a) extract 3-5 lessons and (b) generate a new initial population. Then call `evo-cli reset commit --lessons FILE --new-genomes FILE`."
                }))?
            );
            Ok(())
        }
        ResetAction::Commit { lessons, new_genomes } => {
            let last_era = super::require_active_era(&store).await?;
            let next_number = last_era.number + 1;

            let new_era = Era::new(goal.id, next_number, last_era.population_size);
            store.insert_era(&new_era).await?;
            store.set_active_era(new_era.id).await?;

            let lessons_raw = tokio::fs::read_to_string(&lessons).await?;
            let lessons_list: Vec<String> = serde_json::from_str(&lessons_raw)?;
            for l in &lessons_list {
                store.insert_lesson(new_era.id, goal.id, l).await?;
            }

            // Insert new initial genomes via the same path generation_new uses.
            #[derive(Deserialize)]
            struct NewPrompt {
                text: String,
                #[serde(default = "default_hof")]
                origin: String,
                #[serde(default)]
                parents: Vec<String>,
            }
            fn default_hof() -> String {
                "hall_of_fame".to_string()
            }
            let raw = tokio::fs::read_to_string(&new_genomes).await?;
            let prompts: Vec<NewPrompt> = serde_json::from_str(&raw)?;
            for p in prompts {
                let origin = evo_core::Origin::parse(&p.origin)
                    .unwrap_or(evo_core::Origin::HallOfFame);
                let parents = p
                    .parents
                    .iter()
                    .map(|s| uuid::Uuid::parse_str(s).map_err(Into::into))
                    .collect::<Result<Vec<_>>>()?;
                let g = PromptGenome::new(
                    goal.id,
                    new_era.number,
                    new_era.current_generation,
                    p.text,
                    origin,
                    parents,
                );
                let mut g = g;
                g.status = GenomeStatus::Pending;
                store.insert_genome(&g).await?;
            }

            println!(
                "{}",
                serde_json::to_string_pretty(&serde_json::json!({
                    "new_era": new_era.number,
                    "lessons_stored": lessons_list.len(),
                }))?
            );
            Ok(())
        }
    }
}
