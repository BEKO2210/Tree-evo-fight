mod commands;

use anyhow::Result;
use clap::{Parser, Subcommand};
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "evo-cli", about = "Goal-driven prompt evolution (state-only, no LLM calls)")]
struct Cli {
    /// SQLite DB path
    #[arg(long, default_value = "data/evo.sqlite", global = true)]
    db: PathBuf,

    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Initialize an empty database and data directory.
    Init,
    /// Create or inspect the current goal.
    Goal {
        #[command(subcommand)]
        action: commands::goal::GoalAction,
    },
    /// Dump full state needed for one /evo-step (JSON to stdout).
    Show {
        #[arg(long, default_value_t = false)]
        pretty: bool,
    },
    /// Show concise human-readable status (era, generation, best score, stagnation).
    Status,
    /// Insert new genomes for the current generation (used by /evo-seed and /evo-step).
    GenerationNew {
        /// JSON file: [{ "text": "...", "origin": "seed|mutation|crossover|random", "parents": ["uuid",...] }]
        #[arg(long)]
        input: PathBuf,
    },
    /// Add a single genome quickly (handy for manual testing).
    GenomeAdd {
        #[arg(long)]
        text: String,
        #[arg(long, default_value = "seed")]
        origin: String,
        #[arg(long, value_delimiter = ',')]
        parents: Vec<String>,
    },
    /// Apply a batch of Claude-produced scores to the current generation.
    ScoreBatch {
        /// JSON file: [{ "id": "uuid", "total": 7.5, "breakdown": [{"criterion":"...","points":...}], "reasoning": "..." }]
        #[arg(long)]
        input: PathBuf,
    },
    /// Select Top-N survivors, push best score to history, bump generation, report stagnation.
    Select,
    /// Two-step era reset (lessons extraction in between).
    Reset {
        #[command(subcommand)]
        action: commands::reset::ResetAction,
    },
    /// Export a full era as JSON.
    Export {
        #[arg(long)]
        era: Option<u32>,
    },
    /// Start the dashboard web server.
    Serve {
        #[arg(long, default_value_t = 3030)]
        port: u16,
    },
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .with_target(false)
        .init();

    let cli = Cli::parse();

    match cli.command {
        Command::Init => commands::init::run(&cli.db).await,
        Command::Goal { action } => commands::goal::run(&cli.db, action).await,
        Command::Show { pretty } => commands::show::run(&cli.db, pretty).await,
        Command::Status => commands::status::run(&cli.db).await,
        Command::GenerationNew { input } => commands::generation_new::run(&cli.db, &input).await,
        Command::GenomeAdd { text, origin, parents } => {
            commands::generation_new::run_single(&cli.db, &text, &origin, parents).await
        }
        Command::ScoreBatch { input } => commands::score_batch::run(&cli.db, &input).await,
        Command::Select => commands::select::run(&cli.db).await,
        Command::Reset { action } => commands::reset::run(&cli.db, action).await,
        Command::Export { era } => commands::export::run(&cli.db, era).await,
        Command::Serve { port } => commands::serve::run(&cli.db, port).await,
    }
}
