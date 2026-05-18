---
description: Generate the initial population for the active goal (call once after `goal set`).
---

Bootstrap a goal with an initial diverse population. Strict workflow:

1. Read state:
   ```bash
   ./target/release/evo-cli show > data/scratch/state.json
   ```
   Confirm `era.current_generation == 0` and that no pending/scored genomes exist yet. If they do, stop and tell the user the population is already seeded.

2. Generate exactly `era.population_size` diverse initial prompts that each genuinely attempt the goal in `goal.statement`. Maximise diversity across structure (instruction list vs. story vs. persona vs. step-by-step), tone, length, and assumed input shape. Do not repeat the goal verbatim — these are prompts that lead a downstream agent toward the goal.

3. Write to `data/scratch/seed.json`:
   ```json
   [
     {"text": "<prompt 1>", "origin": "seed"},
     {"text": "<prompt 2>", "origin": "seed"}
   ]
   ```

4. Insert:
   ```bash
   ./target/release/evo-cli generation-new --input data/scratch/seed.json
   ```

5. Report: how many were seeded, then suggest `/evo-step` for the first scoring round.
