use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ScoringMode {
    Heuristic,
    Execute,
    TestCases,
}

impl ScoringMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            ScoringMode::Heuristic => "heuristic",
            ScoringMode::Execute => "execute",
            ScoringMode::TestCases => "test_cases",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "heuristic" => Some(Self::Heuristic),
            "execute" => Some(Self::Execute),
            "test_cases" => Some(Self::TestCases),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RubricCriterion {
    pub name: String,
    pub description: String,
    pub max_points: u8,
}

impl RubricCriterion {
    pub fn new(name: impl Into<String>, description: impl Into<String>, max_points: u8) -> Self {
        Self {
            name: name.into(),
            description: description.into(),
            max_points,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Goal {
    pub id: Uuid,
    pub statement: String,
    pub scoring_mode: ScoringMode,
    pub rubric: Vec<RubricCriterion>,
    pub created_at: DateTime<Utc>,
}

impl Goal {
    pub fn new(statement: impl Into<String>, mode: ScoringMode, rubric: Vec<RubricCriterion>) -> Self {
        Self {
            id: Uuid::new_v4(),
            statement: statement.into(),
            scoring_mode: mode,
            rubric,
            created_at: Utc::now(),
        }
    }

    pub fn max_total_points(&self) -> f32 {
        self.rubric.iter().map(|c| c.max_points as f32).sum()
    }

    pub fn default_rubric() -> Vec<RubricCriterion> {
        vec![
            RubricCriterion::new(
                "clarity",
                "Is the instruction clear and unambiguous?",
                10,
            ),
            RubricCriterion::new(
                "goal_fit",
                "Does the prompt steer toward the goal as stated?",
                10,
            ),
            RubricCriterion::new(
                "specificity",
                "Does it give concrete guidance instead of vague hand-waving?",
                10,
            ),
            RubricCriterion::new(
                "robustness",
                "Would it still work if the input varied? Does it handle edge cases?",
                10,
            ),
        ]
    }
}
