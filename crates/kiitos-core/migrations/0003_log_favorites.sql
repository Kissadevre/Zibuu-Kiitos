-- 1.1: log files saved per host (Sistema → Logs).
CREATE TABLE log_favorite (
    id          TEXT PRIMARY KEY,
    host_id     TEXT    NOT NULL REFERENCES host(id) ON DELETE CASCADE,
    label       TEXT    NOT NULL DEFAULT '',
    path        TEXT    NOT NULL,
    sudo        INTEGER NOT NULL DEFAULT 0,
    created_at  INTEGER NOT NULL,
    UNIQUE (host_id, path)
);
