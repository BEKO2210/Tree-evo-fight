use anyhow::Result;
use std::path::Path;

pub async fn run(db: &Path) -> Result<()> {
    if let Some(parent) = db.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let store = super::open_store(db).await?;
    let _ = store;
    println!("initialized database at {}", db.display());
    Ok(())
}
