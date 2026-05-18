pub mod era;
pub mod genome;
pub mod goal;
pub mod selection;

pub use era::{Era, EraStatus, StagnationCheck};
pub use genome::{GenomeStatus, Origin, PromptGenome, Score, ScoreBreakdown};
pub use goal::{Goal, RubricCriterion, ScoringMode};
pub use selection::{select_survivors, SelectionOutcome};

pub const DEFAULT_POPULATION_SIZE: usize = 8;
pub const DEFAULT_SURVIVAL_RATE: f32 = 0.5;
pub const DEFAULT_MAX_GENERATIONS: u32 = 20;
pub const DEFAULT_STAGNATION_WINDOW: u32 = 6;
pub const DEFAULT_STAGNATION_EPSILON: f32 = 0.5;
pub const STARTING_ELO: f32 = 0.0;
