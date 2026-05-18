CREATE TABLE goals (
    id            TEXT PRIMARY KEY NOT NULL,
    statement     TEXT NOT NULL,
    scoring_mode  TEXT NOT NULL,
    rubric_json   TEXT NOT NULL,
    created_at    TEXT NOT NULL
);

CREATE TABLE eras (
    id                       TEXT PRIMARY KEY NOT NULL,
    goal_id                  TEXT NOT NULL REFERENCES goals(id),
    number                   INTEGER NOT NULL,
    current_generation       INTEGER NOT NULL DEFAULT 0,
    population_size          INTEGER NOT NULL,
    survival_rate            REAL NOT NULL,
    max_generations          INTEGER NOT NULL,
    stagnation_window        INTEGER NOT NULL,
    stagnation_epsilon       REAL NOT NULL,
    best_score_history_json  TEXT NOT NULL DEFAULT '[]',
    status                   TEXT NOT NULL DEFAULT 'active',
    started_at               TEXT NOT NULL,
    ended_at                 TEXT
);
CREATE INDEX idx_eras_goal_number ON eras(goal_id, number);

CREATE TABLE genomes (
    id            TEXT PRIMARY KEY NOT NULL,
    goal_id       TEXT NOT NULL REFERENCES goals(id),
    era           INTEGER NOT NULL,
    generation    INTEGER NOT NULL,
    parents_json  TEXT NOT NULL DEFAULT '[]',
    text          TEXT NOT NULL,
    origin        TEXT NOT NULL,
    status        TEXT NOT NULL DEFAULT 'pending',
    created_at    TEXT NOT NULL
);
CREATE INDEX idx_genomes_era_gen ON genomes(goal_id, era, generation);
CREATE INDEX idx_genomes_status ON genomes(status);

CREATE TABLE scores (
    genome_id      TEXT PRIMARY KEY NOT NULL REFERENCES genomes(id),
    total          REAL NOT NULL,
    breakdown_json TEXT NOT NULL DEFAULT '[]',
    reasoning      TEXT NOT NULL DEFAULT '',
    scored_at      TEXT NOT NULL
);

CREATE TABLE lessons (
    id          TEXT PRIMARY KEY NOT NULL,
    era_id      TEXT NOT NULL REFERENCES eras(id),
    goal_id     TEXT NOT NULL REFERENCES goals(id),
    text        TEXT NOT NULL,
    created_at  TEXT NOT NULL
);
CREATE INDEX idx_lessons_goal ON lessons(goal_id);

CREATE TABLE ancestor_hall (
    id                  TEXT PRIMARY KEY NOT NULL,
    original_genome_id  TEXT NOT NULL REFERENCES genomes(id),
    goal_id             TEXT NOT NULL REFERENCES goals(id),
    era_when_added      INTEGER NOT NULL,
    text                TEXT NOT NULL,
    best_score          REAL NOT NULL,
    added_at            TEXT NOT NULL
);
CREATE INDEX idx_hall_goal ON ancestor_hall(goal_id);

CREATE TABLE settings (
    key   TEXT PRIMARY KEY NOT NULL,
    value TEXT NOT NULL
);

CREATE TABLE events (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    kind        TEXT NOT NULL,
    payload     TEXT NOT NULL,
    created_at  TEXT NOT NULL
);
CREATE INDEX idx_events_created ON events(created_at);
