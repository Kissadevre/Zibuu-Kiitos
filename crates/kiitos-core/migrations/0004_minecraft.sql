-- 1.1: Minecraft servers (RCON console).
CREATE TABLE minecraft_server (
    id                  TEXT PRIMARY KEY,
    name                TEXT    NOT NULL,
    host_id             TEXT REFERENCES host(id) ON DELETE CASCADE,
    -- ssh: RCON through an SSH tunnel to rcon_host on the host; direct: TCP.
    mode                TEXT    NOT NULL DEFAULT 'ssh',
    rcon_host           TEXT    NOT NULL DEFAULT '127.0.0.1',
    rcon_port           INTEGER NOT NULL DEFAULT 25575,
    password_secret_id  TEXT REFERENCES secret(id) ON DELETE SET NULL,
    server_dir          TEXT    NOT NULL DEFAULT '',
    log_path            TEXT    NOT NULL DEFAULT '',
    log_sudo            INTEGER NOT NULL DEFAULT 0,
    -- Commands learnt from `help` (JSON array), for autocompletion.
    completions         TEXT    NOT NULL DEFAULT '[]',
    created_at          INTEGER NOT NULL,
    updated_at          INTEGER NOT NULL
);

-- Console history (last 500 per server; commands that look like they carry
-- credentials are never stored).
CREATE TABLE minecraft_history (
    id         TEXT PRIMARY KEY,
    server_id  TEXT    NOT NULL REFERENCES minecraft_server(id) ON DELETE CASCADE,
    command    TEXT    NOT NULL,
    ts         INTEGER NOT NULL
);
CREATE INDEX minecraft_history_server ON minecraft_history(server_id, ts);
