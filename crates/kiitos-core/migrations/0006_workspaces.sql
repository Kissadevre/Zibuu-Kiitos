-- 1.3: open tabs of the last session (one row, stays on this computer) and
-- named sets of tabs. `layout` is JSON: identifiers, paths and arrangement.
CREATE TABLE last_session (
    id          INTEGER PRIMARY KEY CHECK (id = 1),
    layout      TEXT    NOT NULL,
    updated_at  INTEGER NOT NULL
);

CREATE TABLE saved_workspace (
    id          TEXT PRIMARY KEY,
    name        TEXT    NOT NULL,
    layout      TEXT    NOT NULL,
    created_at  INTEGER NOT NULL,
    updated_at  INTEGER NOT NULL
);
