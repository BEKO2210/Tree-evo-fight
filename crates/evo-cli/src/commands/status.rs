use anyhow::Result;
use evo_core::GenomeStatus;
use std::path::Path;

pub async fn run(db: &Path) -> Result<()> {
    let store = super::open_store(db).await?;
    let goal = match store.active_goal_id().await? {
        Some(id) => store.get_goal(id).await?,
        None => None,
    };
    let Some(goal) = goal else {
        println!("no active goal. run `evo-cli goal set \"...\"` to start.");
        return Ok(());
    };
    let era = super::require_active_era(&store).await?;
    let pop = store.list_genomes_for_era(era.id).await?;
    let pending_now = pop
        .iter()
        .filter(|g| g.generation == era.current_generation && g.status == GenomeStatus::Pending)
        .count();
    let scored_now = pop
        .iter()
        .filter(|g| g.generation == era.current_generation && g.status == GenomeStatus::Scored)
        .count();
    let best = era
        .best_score_history
        .iter()
        .cloned()
        .fold(f32::MIN, f32::max);
    let best_display = if best == f32::MIN { "n/a".into() } else { format!("{:.2}", best) };

    println!("goal:           {}", goal.statement);
    println!("scoring_mode:   {}", goal.scoring_mode.as_str());
    println!("era:            #{} (status: {})", era.number, era.status.as_str());
    println!("generation:     {}", era.current_generation);
    println!("population:     {} (target {})", pop.iter().filter(|g| g.generation == era.current_generation).count(), era.population_size);
    println!("  pending:      {}", pending_now);
    println!("  scored:       {}", scored_now);
    println!("best score:     {} / {:.1}", best_display, goal.max_total_points());
    println!("history:        {:?}", era.best_score_history);
    println!("stagnation:     {:?}", era.check_stagnation());
    Ok(())
}
