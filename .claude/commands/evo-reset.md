---
description: End the current era — extract lessons, archive the best, and seed a new era with hall-of-fame + fresh genomes.
---

Two-phase reset. Run both phases in order.

## Phase 1 — prepare

```bash
./target/release/evo-cli reset prepare > data/scratch/reset_prep.json
```

Read `data/scratch/reset_prep.json`. It returns:
- `closed_era` — the number just closed
- `added_to_hall` — UUIDs auto-archived
- `top_for_lessons` — top 3 genomes of the closed era (with scores + reasonings)
- `bottom_for_lessons` — bottom 3 (with scores + reasonings)

## Phase 2 — derive lessons + seed new era

Compare the top vs. bottom genomes. Identify 3–5 **generalisable lessons** — patterns that transcend this specific era and would help future generations. Each lesson is one sentence, framed as a rule of thumb.

Bad: `"Prompt A used examples."`
Good: `"Concrete examples in the prompt outperform abstract instructions."`

Write to `data/scratch/lessons.json`:
```json
["lesson 1", "lesson 2", "lesson 3"]
```

Then design the new era's initial population. Mix:
- ~30% **hall_of_fame** — copy text of top archived ancestors verbatim (continuity baseline).
- ~30% **mutation** — variants of top ancestors that apply the new lessons. `origin: "mutation"`, `parents: [<original_genome_id from hall>]`.
- ~40% **random** — completely fresh attempts informed by lessons but unconstrained by ancestors. `origin: "random"`.

Total count = `era.population_size` from the closed era (same value carries over).

Write to `data/scratch/new_pop.json`:
```json
[
  {"text": "<prompt>", "origin": "hall_of_fame", "parents": []},
  {"text": "<prompt>", "origin": "mutation", "parents": ["<uuid>"]},
  {"text": "<prompt>", "origin": "random", "parents": []}
]
```

Commit the new era:
```bash
./target/release/evo-cli reset commit --lessons data/scratch/lessons.json --new-genomes data/scratch/new_pop.json
```

Report: era number bumped, lessons stored, new population size, then suggest `/evo-step` to begin generation 0 of the new era.
