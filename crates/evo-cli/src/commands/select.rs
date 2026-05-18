use anyhow::Result;
use evo_core::{select_survivors, GenomeStatus};
use std::path::Path;

pub async fn run(db: &Path) -> Result<()> {
    let store = super::open_store(db).await?;
    let mut era = super::require_active_era(&store).await?;

    let pop = store.list_genomes_current_generation(era.id).await?;
    let outcome = select_survivors(&pop, era.survival_rate);

    for id in &outcome.survivors {
        store.update_genome_status(*id, GenomeStatus::Survived).await?;
    }
    for id in &outcome.eliminated {
        store.update_genome_status(*id, GenomeStatus::Eliminated).await?;
    }

    if let Some(best) = outcome.best_score {
        era.best_score_history.push(best);
    }
    era.current_generation += 1;
    let stagnation = era.check_stagnation();
    store.update_era(&era).await?;

    let target_new = era.population_size.saturating_sub(outcome.survivors.len());
    println!(
        "{}",
        serde_json::to_string_pretty(&serde_json::json!({
            "survivors": outcome.survivors,
            "eliminated": outcome.eliminated,
            "best_score": outcome.best_score,
            "best_score_history": era.best_score_history,
            "new_generation": era.current_generation,
            "stagnation": format!("{:?}", stagnation),
            "needs_reset": stagnation.needs_reset(),
            "target_population_size": era.population_size,
            "survivors_count": outcome.survivors.len(),
            "new_genomes_needed": target_new,
        }))?
    );
    Ok(())
}
