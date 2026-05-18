use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum EraStatus {
    Active,
    Closed,
}

impl EraStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            EraStatus::Active => "active",
            EraStatus::Closed => "closed",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "active" => Some(Self::Active),
            "closed" => Some(Self::Closed),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Era {
    pub id: Uuid,
    pub goal_id: Uuid,
    pub number: u32,
    pub current_generation: u32,
    pub population_size: usize,
    pub survival_rate: f32,
    pub max_generations: u32,
    pub stagnation_window: u32,
    pub stagnation_epsilon: f32,
    pub best_score_history: Vec<f32>,
    pub status: EraStatus,
    pub started_at: DateTime<Utc>,
    pub ended_at: Option<DateTime<Utc>>,
}

impl Era {
    pub fn new(goal_id: Uuid, number: u32, population_size: usize) -> Self {
        Self {
            id: Uuid::new_v4(),
            goal_id,
            number,
            current_generation: 0,
            population_size,
            survival_rate: crate::DEFAULT_SURVIVAL_RATE,
            max_generations: crate::DEFAULT_MAX_GENERATIONS,
            stagnation_window: crate::DEFAULT_STAGNATION_WINDOW,
            stagnation_epsilon: crate::DEFAULT_STAGNATION_EPSILON,
            best_score_history: Vec::new(),
            status: EraStatus::Active,
            started_at: Utc::now(),
            ended_at: None,
        }
    }

    pub fn check_stagnation(&self) -> StagnationCheck {
        if self.current_generation >= self.max_generations {
            return StagnationCheck::MaxGenerations;
        }
        if self.best_score_history.len() < self.stagnation_window as usize + 1 {
            return StagnationCheck::Improving;
        }
        let window = self.stagnation_window as usize;
        let recent = &self.best_score_history[self.best_score_history.len() - window..];
        let before = self.best_score_history[self.best_score_history.len() - window - 1];
        let best_recent = recent.iter().cloned().fold(f32::MIN, f32::max);
        if best_recent - before > self.stagnation_epsilon {
            StagnationCheck::Improving
        } else {
            StagnationCheck::Stagnated
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StagnationCheck {
    Improving,
    Stagnated,
    MaxGenerations,
}

impl StagnationCheck {
    pub fn needs_reset(&self) -> bool {
        matches!(self, Self::Stagnated | Self::MaxGenerations)
    }
}
