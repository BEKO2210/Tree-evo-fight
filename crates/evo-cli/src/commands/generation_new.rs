use anyhow::{anyhow, Result};
use evo_core::{Origin, PromptGenome};
use serde::Deserialize;
use std::path::Path;
use uuid::Uuid;

#[derive(Debug, Deserialize)]
struct NewPrompt {
    text: String,
    #[serde(default = "default_origin")]
    origin: String,
    #[serde(default)]
    parents: Vec<String>,
}

fn default_origin() -> String {
    "seed".to_string()
}

pub async fn run(db: &Path, input: &Path) -> Result<()> {
    let store = super::open_store(db).await?;
    let goal = super::require_active_goal(&store).await?;
    let era = super::require_active_era(&store).await?;

    let raw = tokio::fs::read_to_string(input).await?;
    let prompts: Vec<NewPrompt> = serde_json::from_str(&raw)?;
    if prompts.is_empty() {
        return Err(anyhow!("input file contains no prompts"));
    }

    let mut inserted = Vec::new();
    for p in prompts {
        let origin = Origin::parse(&p.origin)
            .ok_or_else(|| anyhow!("invalid origin: {}", p.origin))?;
        let parents: Vec<Uuid> = p
            .parents
            .iter()
            .map(|s| Uuid::parse_str(s).map_err(Into::into))
            .collect::<Result<Vec<_>>>()?;
        let g = PromptGenome::new(goal.id, era.number, era.current_generation, p.text, origin, parents);
        store.insert_genome(&g).await?;
        inserted.push(serde_json::json!({ "id": g.id, "origin": g.origin.as_str() }));
    }

    println!(
        "{}",
        serde_json::to_string_pretty(&serde_json::json!({
            "inserted": inserted.len(),
            "era": era.number,
            "generation": era.current_generation,
            "ids": inserted,
        }))?
    );
    Ok(())
}

pub async fn run_single(db: &Path, text: &str, origin: &str, parents: Vec<String>) -> Result<()> {
    let store = super::open_store(db).await?;
    let goal = super::require_active_goal(&store).await?;
    let era = super::require_active_era(&store).await?;
    let origin = Origin::parse(origin)
        .ok_or_else(|| anyhow!("invalid origin: {}", origin))?;
    let parents: Vec<Uuid> = parents
        .iter()
        .map(|s| Uuid::parse_str(s).map_err(Into::into))
        .collect::<Result<Vec<_>>>()?;
    let g = PromptGenome::new(goal.id, era.number, era.current_generation, text, origin, parents);
    store.insert_genome(&g).await?;
    println!("{}", serde_json::to_string_pretty(&g)?);
    Ok(())
}
