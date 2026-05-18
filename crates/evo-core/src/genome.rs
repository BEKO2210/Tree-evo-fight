use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Origin {
    Seed,
    Mutation,
    Crossover,
    HallOfFame,
    Random,
}

impl Origin {
    pub fn as_str(&self) -> &'static str {
        match self {
            Origin::Seed => "seed",
            Origin::Mutation => "mutation",
            Origin::Crossover => "crossover",
            Origin::HallOfFame => "hall_of_fame",
            Origin::Random => "random",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "seed" => Some(Self::Seed),
            "mutation" => Some(Self::Mutation),
            "crossover" => Some(Self::Crossover),
            "hall_of_fame" => Some(Self::HallOfFame),
            "random" => Some(Self::Random),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum GenomeStatus {
    Pending,
    Scored,
    Survived,
    Eliminated,
}

impl GenomeStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            GenomeStatus::Pending => "pending",
            GenomeStatus::Scored => "scored",
            GenomeStatus::Survived => "survived",
            GenomeStatus::Eliminated => "eliminated",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "pending" => Some(Self::Pending),
            "scored" => Some(Self::Scored),
            "survived" => Some(Self::Survived),
            "eliminated" => Some(Self::Eliminated),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScoreBreakdown {
    pub criterion: String,
    pub points: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Score {
    pub total: f32,
    pub breakdown: Vec<ScoreBreakdown>,
    pub reasoning: String,
    pub scored_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PromptGenome {
    pub id: Uuid,
    pub goal_id: Uuid,
    pub era: u32,
    pub generation: u32,
    pub parents: Vec<Uuid>,
    pub text: String,
    pub origin: Origin,
    pub score: Option<Score>,
    pub status: GenomeStatus,
    pub created_at: DateTime<Utc>,
}

impl PromptGenome {
    pub fn new(
        goal_id: Uuid,
        era: u32,
        generation: u32,
        text: impl Into<String>,
        origin: Origin,
        parents: Vec<Uuid>,
    ) -> Self {
        Self {
            id: Uuid::new_v4(),
            goal_id,
            era,
            generation,
            parents,
            text: text.into(),
            origin,
            score: None,
            status: GenomeStatus::Pending,
            created_at: Utc::now(),
        }
    }

    pub fn total_score(&self) -> Option<f32> {
        self.score.as_ref().map(|s| s.total)
    }
}
