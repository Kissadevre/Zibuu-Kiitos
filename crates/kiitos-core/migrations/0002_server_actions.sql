-- 1.1: actions on servers (ADR 0010).

-- sudo password per host, sealed in the vault (optional "remember").
ALTER TABLE host ADD COLUMN sudo_secret_id TEXT REFERENCES secret(id) ON DELETE SET NULL;

-- Local log of every action that changes something on a server. Never holds
-- secrets or file contents. Not exported nor backed up.
CREATE TABLE audit_log (
    id         TEXT PRIMARY KEY,
    ts         INTEGER NOT NULL,
    host_id    TEXT,              -- no foreign key: the entry outlives the host
    host_name  TEXT    NOT NULL DEFAULT '',
    module     TEXT    NOT NULL,  -- editor, docker, system, minecraft
    action     TEXT    NOT NULL,
    target     TEXT    NOT NULL DEFAULT '',
    ok         INTEGER NOT NULL,
    detail     TEXT    NOT NULL DEFAULT ''
);
CREATE INDEX audit_log_ts ON audit_log(ts);
