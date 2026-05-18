---
name: evo-step
description: Run ONE complete generation of the Tree-evo-fight prompt-evolution loop. Use whenever the user types `/evo-step` or asks to "advance one generation". The workflow reads pending genomes from the local SQLite store, scores each against the goal's rubric, lets the CLI deterministically select survivors, then generates new genomes (mutations + crossovers + random spawns) to refill the population. Strictly state-only — no external API.
---

# evo-step — one generation of the evolution loop

You orchestrate the evolution. The Rust CLI is the database; YOU are the intelligence (scoring + mutation). Follow this workflow exactly. Do not skip steps and do not invent new ones.

## Prerequisites

- Working directory: the Tree-evo-fight repo root.
- Binary: `./target/release/evo-cli`. If missing, run `cargo build --release` first.
- DB: `data/evo.sqlite` (default). An active goal and era must exist.
- A scratch directory for batch files: `data/scratch/` (create if missing).

If no goal exists yet, tell the user to run:
```
./target/release/evo-cli goal set "<their goal>"
```
…and stop.

## Step 1 — Load state

```bash
./target/release/evo-cli show > data/scratch/state.json
```

Read `data/scratch/state.json`. It contains:
- `goal` (statement, scoring_mode, rubric)
- `era` (number, current_generation, population_size, survival_rate, …)
- `pending` — genomes you must score this turn
- `last_gen_survivors` and `last_gen_eliminated_for_learning` — context from the previous generation, useful when designing mutations
- `lessons` — generalised lessons carried over from prior eras
- `hall_of_fame_top` — best ancestors ever
- `stagnation_check`

If `pending` is empty:
- If `current_generation == 0` and no scored genomes exist, the user has not seeded yet. Tell them to run `/evo-seed`.
- Otherwise selection already happened but no new genomes were generated. Skip to Step 4.

## Step 2 — Score every pending genome

For each genome in `pending`, score it against the rubric in `goal.rubric`. Apply the goal's `scoring_mode`:
- `heuristic` — judge the prompt itself. Walk the rubric: assign points per criterion (0..max_points), brief reasoning citing specific phrasing.
- `execute` — mentally run the prompt as if you were an LLM receiving it, then score the output you would produce. Reasoning must mention the output.
- `test_cases` — apply each test case in `test_cases/` (if present) and score on pass-rate per criterion.

Be honest and consistent. The judge's job is to make the population get better — inflated scores stall evolution. A 10/10 only when there is genuinely nothing to improve under that criterion.

Write the result to `data/scratch/scores.json` as a JSON array:
```json
[
  {
    "id": "<genome uuid from pending>",
    "total": 27.5,
    "breakdown": [
      {"criterion": "clarity", "points": 8.0},
      {"criterion": "goal_fit", "points": 9.5},
      {"criterion": "specificity", "points": 6.0},
      {"criterion": "robustness", "points": 4.0}
    ],
    "reasoning": "Clear opening, strong goal alignment, but no concrete examples; would break if the audience changed."
  }
]
```

`total` MUST equal the sum of `breakdown.points` and MUST be within `[0, goal.max_total_points()]`. Include every pending genome.

Apply scores:
```bash
./target/release/evo-cli score-batch --input data/scratch/scores.json
```

## Step 3 — Run deterministic selection

```bash
./target/release/evo-cli select > data/scratch/select.json
```

Read `data/scratch/select.json`. Fields you care about:
- `new_generation` — the generation number for the new genomes you create next.
- `survivors` (UUIDs) — eligible parents.
- `new_genomes_needed` — how many new prompts to produce.
- `stagnation` (`Improving` | `Stagnated` | `MaxGenerations`) and `needs_reset` (bool).

If `needs_reset == true`, do NOT continue. Tell the user the era is at its limit and recommend `/evo-reset`. Stop.

## Step 4 — Design the new generation

Generate exactly `new_genomes_needed` new prompts. Mix the operators:
- ~60% **mutation** — pick a survivor (favour higher scorers), make a targeted change addressing the weakest rubric criterion in its scoring `reasoning`. Set `origin: "mutation"` and `parents: [<survivor uuid>]`.
- ~30% **crossover** — combine two survivors' strengths (e.g. instruction structure from one, tone from another). `origin: "crossover"`, `parents: [<uuid>, <uuid>]`.
- ~10% **random** — a fresh, surprising approach unrelated to survivors, to maintain diversity. `origin: "random"`, `parents: []`.

If `lessons` is non-empty, every mutation/crossover should consciously apply at least one lesson. Brief one-liner in the prompt itself if useful — don't write it in the wrapping JSON.

Avoid copying a survivor verbatim — that wastes a slot.

Write to `data/scratch/new_genomes.json`:
```json
[
  {"text": "<prompt 1>", "origin": "mutation", "parents": ["<uuid>"]},
  {"text": "<prompt 2>", "origin": "crossover", "parents": ["<uuid>", "<uuid>"]},
  {"text": "<prompt 3>", "origin": "random", "parents": []}
]
```

Insert them:
```bash
./target/release/evo-cli generation-new --input data/scratch/new_genomes.json
```

## Step 5 — Report

Show the user a compact summary:
- Generation that just completed (the one we scored): N → N+1
- Best score this generation vs. previous (delta)
- Survivors (count) and best survivor's text (truncated to ~120 chars)
- New genomes added (count, breakdown by origin)
- Stagnation status

Suggest the next step:
- If progressing: "type `/evo-step` to run the next generation"
- If close to max-gen or stagnating: "consider `/evo-reset` soon"

## Failure handling

- If any CLI call returns non-zero, surface its stderr verbatim and stop.
- If `data/scratch/state.json` parses but is missing fields you need, surface that as a bug to the user — do NOT silently improvise.
- Never edit the SQLite file directly. The CLI is the only writer.
