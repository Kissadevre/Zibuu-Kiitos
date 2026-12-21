-- Kiitos initial schema. See docs/MODELO-DATOS.md.
-- Ids are UUID v7 text; timestamps are Unix milliseconds (INTEGER).

CREATE TABLE vault_meta (
    id          INTEGER PRIMARY KEY CHECK (id = 1),
    data        TEXT    NOT NULL, -- JSON VaultMeta
    created_at  INTEGER NOT NULL,
    updated_at  INTEGER NOT NULL
);

CREATE TABLE secret (
    id          TEXT PRIMARY KEY,
    kind        TEXT    NOT NULL,
    nonce       BLOB    NOT NULL,
    ciphertext  BLOB    NOT NULL,
    created_at  INTEGER NOT NULL,
    updated_at  INTEGER NOT NULL
);

CREATE TABLE setting (
    key    TEXT PRIMARY KEY,
    value  TEXT NOT NULL -- JSON
);

CREATE TABLE ssh_key (
    id                    TEXT PRIMARY KEY,
    name                  TEXT    NOT NULL,
    algorithm             TEXT    NOT NULL,
    bits                  INTEGER,
    comment               TEXT    NOT NULL DEFAULT '',
    fingerprint_sha256    TEXT    NOT NULL,
    public_key            TEXT    NOT NULL,
    private_secret_id     TEXT    NOT NULL REFERENCES secret(id),
    has_passphrase        INTEGER NOT NULL DEFAULT 0,
    passphrase_secret_id  TEXT REFERENCES secret(id),
    created_at            INTEGER NOT NULL,
    updated_at            INTEGER NOT NULL
);

CREATE TABLE identity (
    id                  TEXT PRIMARY KEY,
    name                TEXT    NOT NULL,
    username            TEXT    NOT NULL,
    auth_method         TEXT    NOT NULL, -- password | key | agent | ask
    key_id              TEXT REFERENCES ssh_key(id) ON DELETE SET NULL,
    password_secret_id  TEXT REFERENCES secret(id) ON DELETE SET NULL,
    created_at          INTEGER NOT NULL,
    updated_at          INTEGER NOT NULL
);

CREATE TABLE host_group (
    id                   TEXT PRIMARY KEY,
    parent_id            TEXT REFERENCES host_group(id) ON DELETE CASCADE,
    name                 TEXT    NOT NULL,
    color                TEXT,
    sort                 INTEGER NOT NULL DEFAULT 0,
    default_port         INTEGER,
    default_username     TEXT,
    default_identity_id  TEXT REFERENCES identity(id) ON DELETE SET NULL,
    created_at           INTEGER NOT NULL,
    updated_at           INTEGER NOT NULL
);

CREATE TABLE terminal_profile (
    id              TEXT PRIMARY KEY,
    name            TEXT    NOT NULL,
    theme           TEXT    NOT NULL DEFAULT 'zibuu-night',
    font_family     TEXT    NOT NULL DEFAULT 'JetBrains Mono',
    font_size       INTEGER NOT NULL DEFAULT 14,
    cursor_style    TEXT    NOT NULL DEFAULT 'block',
    scrollback      INTEGER NOT NULL DEFAULT 10000,
    copy_on_select  INTEGER NOT NULL DEFAULT 0,
    bell            INTEGER NOT NULL DEFAULT 0,
    created_at      INTEGER NOT NULL,
    updated_at      INTEGER NOT NULL
);

CREATE TABLE host (
    id                   TEXT PRIMARY KEY,
    group_id             TEXT REFERENCES host_group(id) ON DELETE SET NULL,
    name                 TEXT    NOT NULL,
    address              TEXT    NOT NULL,
    port                 INTEGER,
    username             TEXT,
    auth_method          TEXT, -- password | key | agent | identity | ask; NULL = inherit
    identity_id          TEXT REFERENCES identity(id) ON DELETE SET NULL,
    key_id               TEXT REFERENCES ssh_key(id) ON DELETE SET NULL,
    password_secret_id   TEXT REFERENCES secret(id) ON DELETE SET NULL,
    jump_host_id         TEXT REFERENCES host(id) ON DELETE SET NULL,
    agent_forwarding     INTEGER NOT NULL DEFAULT 0,
    keepalive_secs       INTEGER,
    env                  TEXT    NOT NULL DEFAULT '{}', -- JSON object
    startup_command      TEXT,
    terminal_profile_id  TEXT REFERENCES terminal_profile(id) ON DELETE SET NULL,
    color                TEXT,
    notes                TEXT    NOT NULL DEFAULT '',
    favorite             INTEGER NOT NULL DEFAULT 0,
    os_hint              TEXT,
    created_at           INTEGER NOT NULL,
    updated_at           INTEGER NOT NULL
);
CREATE INDEX idx_host_group ON host(group_id);

CREATE TABLE tag (
    id    TEXT PRIMARY KEY,
    name  TEXT NOT NULL UNIQUE COLLATE NOCASE
);

CREATE TABLE host_tag (
    host_id  TEXT NOT NULL REFERENCES host(id) ON DELETE CASCADE,
    tag_id   TEXT NOT NULL REFERENCES tag(id) ON DELETE CASCADE,
    PRIMARY KEY (host_id, tag_id)
);

CREATE TABLE port_forward (
    id            TEXT PRIMARY KEY,
    host_id       TEXT    NOT NULL REFERENCES host(id) ON DELETE CASCADE,
    kind          TEXT    NOT NULL, -- local | remote | dynamic
    bind_address  TEXT    NOT NULL DEFAULT '127.0.0.1',
    bind_port     INTEGER NOT NULL,
    target_host   TEXT,
    target_port   INTEGER,
    auto_start    INTEGER NOT NULL DEFAULT 0,
    created_at    INTEGER NOT NULL,
    updated_at    INTEGER NOT NULL
);

CREATE TABLE known_host (
    id                  TEXT PRIMARY KEY,
    host_pattern        TEXT    NOT NULL, -- host:port
    key_type            TEXT    NOT NULL,
    fingerprint_sha256  TEXT    NOT NULL,
    public_key          TEXT    NOT NULL,
    first_seen          INTEGER NOT NULL,
    last_seen           INTEGER NOT NULL,
    UNIQUE (host_pattern, key_type)
);

CREATE TABLE local_shell (
    id       TEXT PRIMARY KEY,
    name     TEXT NOT NULL,
    program  TEXT NOT NULL,
    args     TEXT NOT NULL DEFAULT '[]',
    cwd      TEXT,
    env      TEXT NOT NULL DEFAULT '{}'
);

CREATE TABLE sftp_bookmark (
    id       TEXT PRIMARY KEY,
    host_id  TEXT REFERENCES host(id) ON DELETE CASCADE, -- NULL = local
    path     TEXT NOT NULL,
    name     TEXT NOT NULL
);

CREATE TABLE transfer_log (
    id           TEXT PRIMARY KEY,
    source       TEXT    NOT NULL,
    destination  TEXT    NOT NULL,
    bytes        INTEGER NOT NULL DEFAULT 0,
    status       TEXT    NOT NULL,
    error        TEXT,
    started_at   INTEGER NOT NULL,
    finished_at  INTEGER
);

CREATE TABLE notification_channel (
    id         TEXT PRIMARY KEY,
    kind       TEXT NOT NULL, -- native | webhook | telegram
    name       TEXT NOT NULL,
    config     TEXT NOT NULL DEFAULT '{}',
    secret_id  TEXT REFERENCES secret(id) ON DELETE SET NULL,
    enabled    INTEGER NOT NULL DEFAULT 1,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);

CREATE TABLE monitor (
    id                   TEXT PRIMARY KEY,
    name                 TEXT    NOT NULL,
    kind                 TEXT    NOT NULL,
    host_id              TEXT REFERENCES host(id) ON DELETE SET NULL,
    group_name           TEXT,
    target               TEXT    NOT NULL,
    config               TEXT    NOT NULL DEFAULT '{}',
    secret_id            TEXT REFERENCES secret(id) ON DELETE SET NULL,
    interval_secs        INTEGER NOT NULL DEFAULT 60,
    timeout_secs         INTEGER NOT NULL DEFAULT 10,
    retries              INTEGER NOT NULL DEFAULT 1,
    retry_interval_secs  INTEGER NOT NULL DEFAULT 20,
    enabled              INTEGER NOT NULL DEFAULT 1,
    paused_until         INTEGER,
    reminder_minutes     INTEGER,
    created_at           INTEGER NOT NULL,
    updated_at           INTEGER NOT NULL
);

CREATE TABLE monitor_channel (
    monitor_id  TEXT NOT NULL REFERENCES monitor(id) ON DELETE CASCADE,
    channel_id  TEXT NOT NULL REFERENCES notification_channel(id) ON DELETE CASCADE,
    PRIMARY KEY (monitor_id, channel_id)
);

CREATE TABLE check_result (
    monitor_id  TEXT    NOT NULL REFERENCES monitor(id) ON DELETE CASCADE,
    ts_ms       INTEGER NOT NULL,
    status      TEXT    NOT NULL, -- up | down | degraded
    latency_ms  REAL,
    message     TEXT    NOT NULL DEFAULT '',
    data        TEXT
);
CREATE INDEX idx_check_result ON check_result(monitor_id, ts_ms);

CREATE TABLE check_rollup (
    monitor_id      TEXT    NOT NULL REFERENCES monitor(id) ON DELETE CASCADE,
    hour_ts_ms      INTEGER NOT NULL,
    up_count        INTEGER NOT NULL DEFAULT 0,
    down_count      INTEGER NOT NULL DEFAULT 0,
    degraded_count  INTEGER NOT NULL DEFAULT 0,
    observed_ms     INTEGER NOT NULL DEFAULT 0,
    latency_avg     REAL,
    latency_p95     REAL,
    latency_max     REAL,
    PRIMARY KEY (monitor_id, hour_ts_ms)
);

CREATE TABLE monitor_event (
    monitor_id   TEXT    NOT NULL REFERENCES monitor(id) ON DELETE CASCADE,
    ts_ms        INTEGER NOT NULL,
    from_status  TEXT,
    to_status    TEXT    NOT NULL,
    message      TEXT    NOT NULL DEFAULT '',
    notified     INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX idx_monitor_event ON monitor_event(monitor_id, ts_ms);

CREATE TABLE app_session (
    id             TEXT PRIMARY KEY,
    started_at_ms  INTEGER NOT NULL,
    ended_at_ms    INTEGER NOT NULL,
    kind           TEXT    NOT NULL DEFAULT 'running'
);

CREATE TABLE zabbix_server (
    id                  TEXT PRIMARY KEY,
    name                TEXT    NOT NULL,
    url                 TEXT    NOT NULL,
    token_secret_id     TEXT REFERENCES secret(id) ON DELETE SET NULL,
    verify_tls          INTEGER NOT NULL DEFAULT 1,
    poll_interval_secs  INTEGER NOT NULL DEFAULT 30,
    min_severity_notify INTEGER NOT NULL DEFAULT 3,
    api_version         TEXT,
    created_at          INTEGER NOT NULL,
    updated_at          INTEGER NOT NULL
);

CREATE TABLE zabbix_link (
    host_id           TEXT NOT NULL REFERENCES host(id) ON DELETE CASCADE,
    zabbix_server_id  TEXT NOT NULL REFERENCES zabbix_server(id) ON DELETE CASCADE,
    zabbix_hostid     TEXT NOT NULL,
    match_kind        TEXT NOT NULL DEFAULT 'manual',
    PRIMARY KEY (host_id, zabbix_server_id)
);

CREATE TABLE snippet (
    id         TEXT PRIMARY KEY,
    name       TEXT NOT NULL,
    script     TEXT NOT NULL,
    shell      TEXT NOT NULL DEFAULT 'sh',
    variables  TEXT NOT NULL DEFAULT '[]',
    tags       TEXT NOT NULL DEFAULT '[]',
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);

CREATE TABLE automation (
    id                 TEXT PRIMARY KEY,
    name               TEXT    NOT NULL,
    description        TEXT    NOT NULL DEFAULT '',
    targets            TEXT    NOT NULL DEFAULT '{}',
    variables          TEXT    NOT NULL DEFAULT '[]',
    schedule           TEXT,
    missed_run_policy  TEXT    NOT NULL DEFAULT 'skip',
    concurrency        INTEGER NOT NULL DEFAULT 4,
    stop_on_error      INTEGER NOT NULL DEFAULT 1,
    notify             TEXT    NOT NULL DEFAULT 'errors',
    enabled            INTEGER NOT NULL DEFAULT 1,
    last_scheduled_at  INTEGER,
    created_at         INTEGER NOT NULL,
    updated_at         INTEGER NOT NULL
);

CREATE TABLE automation_step (
    id             TEXT PRIMARY KEY,
    automation_id  TEXT    NOT NULL REFERENCES automation(id) ON DELETE CASCADE,
    position       INTEGER NOT NULL,
    kind           TEXT    NOT NULL,
    config         TEXT    NOT NULL DEFAULT '{}'
);

CREATE TABLE automation_run (
    id             TEXT PRIMARY KEY,
    automation_id  TEXT    NOT NULL REFERENCES automation(id) ON DELETE CASCADE,
    trigger_kind   TEXT    NOT NULL,
    status         TEXT    NOT NULL,
    started_at     INTEGER NOT NULL,
    finished_at    INTEGER
);

CREATE TABLE automation_run_host (
    run_id       TEXT NOT NULL REFERENCES automation_run(id) ON DELETE CASCADE,
    host_id      TEXT NOT NULL,
    host_name    TEXT NOT NULL,
    status       TEXT NOT NULL,
    exit_code    INTEGER,
    output       TEXT NOT NULL DEFAULT '',
    started_at   INTEGER,
    finished_at  INTEGER,
    PRIMARY KEY (run_id, host_id)
);
