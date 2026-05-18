use anyhow::Result;
use std::path::Path;

pub async fn run(db: &Path, era_number: Option<u32>) -> Result<()> {
    let store = super::open_store(db).await?;
    let goal = super::require_active_goal(&store).await?;
    let eras = store.list_eras(goal.id).await?;
    let target = match era_number {
        Some(n) => eras.iter().find(|e| e.number == n).cloned(),
        None => super::require_active_era(&store).await.ok(),
    };
    let Some(target) = target else {
        return Err(anyhow::anyhow!("era not found"));
    };
    let genomes = store.list_genomes_for_era(target.id).await?;
    let lessons = store.list_lessons(goal.id, 100).await?;
    let hall = store.list_hall(goal.id).await?;
    println!(
        "{}",
        serde_json::to_string_pretty(&serde_json::json!({
            "goal": goal,
            "era": target,
            "genomes": genomes,
            "lessons": lessons,
            "hall_of_fame": hall,
        }))?
    );
    Ok(())
}
