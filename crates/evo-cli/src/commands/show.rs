use anyhow::Result;
use evo_core::{GenomeStatus, PromptGenome};
use serde::Serialize;
use std::path::Path;

#[derive(Serialize)]
struct ShowOutput {
    goal: evo_core::Goal,
    era: evo_core::Era,
    rubric_max_points: f32,
    target_population_size: usize,
    current_generation: u32,
    pending: Vec<PromptGenome>,
    scored: Vec<PromptGenome>,
    last_gen_survivors: Vec<PromptGenome>,
    last_gen_eliminated_for_learning: Vec<PromptGenome>,
    lessons: Vec<String>,
    hall_of_fame_top: Vec<evo_store::HallEntry>,
    stagnation_check: String,
}

pub async fn run(db: &Path, pretty: bool) -> Result<()> {
    let store = super::open_store(db).await?;
    let goal = super::require_active_goal(&store).await?;
    let era = super::require_active_era(&store).await?;

    let all_for_era = store.list_genomes_for_era(era.id).await?;
    let lessons = store.list_lessons(goal.id, 10).await?;
    let hall = store.list_hall(goal.id).await?;

    let current = era.current_generation;
    let pending: Vec<PromptGenome> = all_for_era
        .iter()
        .filter(|g| g.generation == current && g.status == GenomeStatus::Pending)
        .cloned()
        .collect();
    let scored: Vec<PromptGenome> = all_for_era
        .iter()
        .filter(|g| g.generation == current && g.status == GenomeStatus::Scored)
        .cloned()
        .collect();

    let last_gen = current.checked_sub(1);
    let (last_gen_survivors, last_gen_eliminated_for_learning) = if let Some(g) = last_gen {
        let last: Vec<PromptGenome> = all_for_era.iter().filter(|x| x.generation == g).cloned().collect();
        let survivors = last
            .iter()
            .filter(|x| x.status == GenomeStatus::Survived)
            .cloned()
            .collect();
        let mut eliminated: Vec<PromptGenome> = last
            .iter()
            .filter(|x| x.status == GenomeStatus::Eliminated)
            .cloned()
            .collect();
        eliminated.sort_by(|a, b| {
            b.total_score()
                .unwrap_or(f32::MIN)
                .partial_cmp(&a.total_score().unwrap_or(f32::MIN))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        eliminated.truncate(3);
        (survivors, eliminated)
    } else {
        (Vec::new(), Vec::new())
    };

    let out = ShowOutput {
        rubric_max_points: goal.max_total_points(),
        target_population_size: era.population_size,
        current_generation: current,
        pending,
        scored,
        last_gen_survivors,
        last_gen_eliminated_for_learning,
        lessons,
        hall_of_fame_top: hall.into_iter().take(5).collect(),
        stagnation_check: format!("{:?}", era.check_stagnation()),
        goal,
        era,
    };

    let s = if pretty {
        serde_json::to_string_pretty(&out)?
    } else {
        serde_json::to_string(&out)?
    };
    println!("{}", s);
    Ok(())
}
