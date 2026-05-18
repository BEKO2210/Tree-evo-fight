use crate::genome::{GenomeStatus, PromptGenome};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct SelectionOutcome {
    pub survivors: Vec<Uuid>,
    pub eliminated: Vec<Uuid>,
    pub best_score: Option<f32>,
}

/// Pure function — Top-N selection. The store layer applies the resulting status updates.
pub fn select_survivors(genomes: &[PromptGenome], survival_rate: f32) -> SelectionOutcome {
    let mut scored: Vec<&PromptGenome> = genomes
        .iter()
        .filter(|g| g.status == GenomeStatus::Scored && g.score.is_some())
        .collect();

    if scored.is_empty() {
        return SelectionOutcome {
            survivors: Vec::new(),
            eliminated: Vec::new(),
            best_score: None,
        };
    }

    scored.sort_by(|a, b| {
        b.total_score()
            .unwrap_or(f32::MIN)
            .partial_cmp(&a.total_score().unwrap_or(f32::MIN))
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    let total = scored.len();
    let survive_count = ((total as f32) * survival_rate).ceil() as usize;
    let survive_count = survive_count.max(1).min(total);

    let survivors: Vec<Uuid> = scored.iter().take(survive_count).map(|g| g.id).collect();
    let eliminated: Vec<Uuid> = scored.iter().skip(survive_count).map(|g| g.id).collect();
    let best_score = scored[0].total_score();

    SelectionOutcome {
        survivors,
        eliminated,
        best_score,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::genome::{Origin, Score, ScoreBreakdown};
    use chrono::Utc;
    use uuid::Uuid;

    fn mk_scored(score: f32) -> PromptGenome {
        let mut g = PromptGenome::new(Uuid::new_v4(), 1, 1, "p", Origin::Seed, vec![]);
        g.status = GenomeStatus::Scored;
        g.score = Some(Score {
            total: score,
            breakdown: vec![ScoreBreakdown {
                criterion: "x".to_string(),
                points: score,
            }],
            reasoning: "test".to_string(),
            scored_at: Utc::now(),
        });
        g
    }

    #[test]
    fn picks_top_half() {
        let pop = vec![mk_scored(8.0), mk_scored(4.0), mk_scored(9.0), mk_scored(2.0)];
        let outcome = select_survivors(&pop, 0.5);
        assert_eq!(outcome.survivors.len(), 2);
        assert_eq!(outcome.eliminated.len(), 2);
        assert_eq!(outcome.best_score, Some(9.0));
    }

    #[test]
    fn empty_input_yields_empty_outcome() {
        let outcome = select_survivors(&[], 0.5);
        assert!(outcome.survivors.is_empty());
        assert_eq!(outcome.best_score, None);
    }

    #[test]
    fn always_keeps_at_least_one() {
        let pop = vec![mk_scored(5.0)];
        let outcome = select_survivors(&pop, 0.1);
        assert_eq!(outcome.survivors.len(), 1);
    }

    #[test]
    fn ignores_pending_genomes() {
        let mut pop = vec![mk_scored(5.0)];
        pop.push(PromptGenome::new(
            Uuid::new_v4(),
            1,
            1,
            "x",
            Origin::Seed,
            vec![],
        ));
        let outcome = select_survivors(&pop, 0.5);
        assert_eq!(outcome.survivors.len(), 1);
    }
}
