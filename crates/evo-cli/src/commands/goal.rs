use anyhow::{anyhow, Result};
use clap::Subcommand;
use evo_core::{Era, Goal, RubricCriterion, ScoringMode, DEFAULT_POPULATION_SIZE};
use std::path::{Path, PathBuf};

#[derive(Subcommand)]
pub enum GoalAction {
    /// Create a new goal. Closes the current era (if any) and starts era #1 for the new goal.
    Set {
        /// The goal statement (one sentence describing the target outcome of evolved prompts).
        statement: String,
        /// Scoring mode: heuristic | execute | test_cases
        #[arg(long, default_value = "heuristic")]
        mode: String,
        /// Optional path to a rubric JSON: [{"name":"...","description":"...","max_points":10},...]
        #[arg(long)]
        rubric_file: Option<PathBuf>,
        /// Optional population size override.
        #[arg(long)]
        population: Option<usize>,
    },
    /// Show the active goal as JSON.
    Show,
}

pub async fn run(db: &Path, action: GoalAction) -> Result<()> {
    let store = super::open_store(db).await?;
    match action {
        GoalAction::Set {
            statement,
            mode,
            rubric_file,
            population,
        } => {
            let scoring_mode = ScoringMode::parse(&mode)
                .ok_or_else(|| anyhow!("invalid mode {} (heuristic|execute|test_cases)", mode))?;
            let rubric = match rubric_file {
                Some(p) => {
                    let s = tokio::fs::read_to_string(&p).await?;
                    let r: Vec<RubricCriterion> = serde_json::from_str(&s)?;
                    if r.is_empty() {
                        return Err(anyhow!("rubric file is empty"));
                    }
                    r
                }
                None => Goal::default_rubric(),
            };
            let goal = Goal::new(statement, scoring_mode, rubric);
            store.insert_goal(&goal).await?;
            store.set_active_goal(goal.id).await?;

            let pop_size = population.unwrap_or(DEFAULT_POPULATION_SIZE);
            let era = Era::new(goal.id, 1, pop_size);
            store.insert_era(&era).await?;
            store.set_active_era(era.id).await?;

            println!(
                "{}",
                serde_json::to_string_pretty(&serde_json::json!({
                    "goal": goal,
                    "era": era,
                }))?
            );
            Ok(())
        }
        GoalAction::Show => {
            let goal = super::require_active_goal(&store).await?;
            println!("{}", serde_json::to_string_pretty(&goal)?);
            Ok(())
        }
    }
}
