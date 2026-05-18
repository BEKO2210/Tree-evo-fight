pub mod export;
pub mod generation_new;
pub mod goal;
pub mod init;
pub mod reset;
pub mod score_batch;
pub mod select;
pub mod serve;
pub mod show;
pub mod status;

use anyhow::{anyhow, Result};
use evo_core::{Era, Goal};
use evo_store::Store;
use std::path::Path;

pub async fn open_store(db: &Path) -> Result<Store> {
    Store::open(db).await
}

pub async fn require_active_goal(store: &Store) -> Result<Goal> {
    let id = store
        .active_goal_id()
        .await?
        .ok_or_else(|| anyhow!("no active goal — run `evo-cli goal set ...` first"))?;
    store
        .get_goal(id)
        .await?
        .ok_or_else(|| anyhow!("active goal id {} not found", id))
}

pub async fn require_active_era(store: &Store) -> Result<Era> {
    let id = store
        .active_era_id()
        .await?
        .ok_or_else(|| anyhow!("no active era — set a goal first to start one"))?;
    store
        .get_era(id)
        .await?
        .ok_or_else(|| anyhow!("active era id {} not found", id))
}

