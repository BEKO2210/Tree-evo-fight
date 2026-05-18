# Tree-evo-fight

Goal-driven prompt evolution — without any external LLM API.

## Idea

You define a **goal** ("a prompt that explains photosynthesis to a 4-year-old").
The system keeps a small population of candidate prompts, scores each one against
a **rubric**, and keeps only the best. Survivors breed (mutation + crossover),
losers are replaced. Over **generations** the population gets better. When an
**era** stagnates or runs out of generations, the best prompts move into a
permanent **Hall of Fame**, the system distils **lessons** from what worked,
and a fresh era starts on a higher plateau — guaranteed never to regress below
the best Hall of Fame ancestor.

The trick: **no LLM API key required**. The Rust CLI is purely the database
and the deterministic mechanics (selection, era lifecycle). The intelligence
(scoring + mutation) is supplied by **Claude Code itself** in your session,
driven by a strict skill workflow.

## Architecture

```
   ┌────────────────────────────────────────────┐
   │  Claude Code session                        │
   │  /evo-seed, /evo-step, /evo-reset           │
   │                                             │
   │  reads state via `evo-cli show`             │
   │  writes scores/new genomes as JSON files    │
   │  CLI picks them up                          │
   └──────────────┬─────────────────────────────┘
                  │
                  ▼
   ┌────────────────────────────────────────────┐
   │  evo-cli (Rust, NO HTTP calls)              │
   │  SQLite-backed state machine                │
   │  ────────────────────────────────           │
   │  evo-core   (genomes, era, selection)       │
   │  evo-store  (sqlx repository)               │
   │  evo-dashboard (Axum + SSE live view)       │
   └────────────────────────────────────────────┘
```

## Quickstart

```bash
cargo build --release

# 1. Create the database.
./target/release/evo-cli init

# 2. Define what you want prompts to achieve.
./target/release/evo-cli goal set "Schreibe einen Prompt, der einer 4-Jährigen Photosynthese erklärt"

# 3. In Claude Code, seed and run generations:
#    /evo-seed                    # generates the initial population
#    /evo-step                    # scores → selects → mutates → next gen
#    /evo-step                    # ...keep going until status shows stagnation
#    /evo-reset                   # archive best, extract lessons, start era #2

# 4. Watch live:
./target/release/evo-cli serve    # http://localhost:3030
```

## Commands

```
evo-cli init                                         # create database
evo-cli goal set <statement> [--mode ...] [--population N] [--rubric-file PATH]
evo-cli goal show
evo-cli show [--pretty]                              # full state dump (JSON) for /evo-step
evo-cli status                                       # human-readable summary
evo-cli generation-new --input PATH                  # insert new genomes
evo-cli score-batch --input PATH                     # apply Claude's scores
evo-cli select                                       # Top-N survive, generation +1
evo-cli reset prepare                                # close era, archive top, dump for lessons
evo-cli reset commit --lessons FILE --new-genomes FILE
evo-cli export [--era N]                             # JSON export of an era
evo-cli serve [--port 3030]                          # dashboard
```

All commands operate on `data/evo.sqlite` by default; override with `--db PATH`.

## Files

- `crates/evo-core` — pure domain types: `Goal`, `Era`, `PromptGenome`, selection.
- `crates/evo-store` — SQLite via `sqlx`, migrations under `migrations/`.
- `crates/evo-cli` — `evo-cli` binary with all subcommands.
- `crates/evo-dashboard` — Axum web server + SSE.
- `dashboard/static/` — vanilla-JS dashboard.
- `.claude/skills/evo-step/SKILL.md` — the deterministic workflow Claude must follow.
- `.claude/commands/evo-{seed,step,reset}.md` — slash-command entry points.

## The Era lifecycle

```
init → goal set → /evo-seed → /evo-step* → (stagnation) → /evo-reset → /evo-step* → …
                              best score                   hall of fame
                              tracked per gen              + lessons carry forward
```

A reset never starts from zero — the new era is seeded ~30% with verbatim
ancestors, ~30% with their mutations under the new lessons, and ~40% with fresh
attempts. The two best ancestors are baseline-scored against the same rubric
in the new era so you can see directly whether the new era is improving past
the old plateau.

## Tests

```bash
cargo test --workspace
```

Unit tests for the selection function and a SQLite round-trip test for the
store. End-to-end loops are validated via the CLI smoke pattern documented
above.
