use anyhow::Result;
use std::path::Path;

pub async fn run(db: &Path, port: u16) -> Result<()> {
    let store = super::open_store(db).await?;
    evo_dashboard::serve(store, port).await
}
