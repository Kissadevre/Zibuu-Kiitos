-- 1.1: remote desktops (VNC) and saved mosaics.
CREATE TABLE vnc_desktop (
    id                  TEXT PRIMARY KEY,
    name                TEXT    NOT NULL,
    host_id             TEXT REFERENCES host(id) ON DELETE CASCADE,
    -- ssh: through an SSH tunnel to vnc_host on the host; direct: TCP.
    mode                TEXT    NOT NULL DEFAULT 'ssh',
    vnc_host            TEXT    NOT NULL DEFAULT '127.0.0.1',
    vnc_port            INTEGER NOT NULL DEFAULT 5900,
    -- NULL: the server asks for no password.
    password_secret_id  TEXT REFERENCES secret(id) ON DELETE SET NULL,
    -- Large view: noVNC quality (0-9) and compression (0-9).
    quality             INTEGER NOT NULL DEFAULT 6,
    compression         INTEGER NOT NULL DEFAULT 2,
    created_at          INTEGER NOT NULL,
    updated_at          INTEGER NOT NULL
);

CREATE TABLE vnc_mosaic (
    id           TEXT PRIMARY KEY,
    name         TEXT    NOT NULL,
    -- 0: the grid adapts to the number of desktops.
    columns      INTEGER NOT NULL DEFAULT 0,
    -- Tiles: low quality, high compression by default.
    quality      INTEGER NOT NULL DEFAULT 2,
    compression  INTEGER NOT NULL DEFAULT 9,
    created_at   INTEGER NOT NULL,
    updated_at   INTEGER NOT NULL
);

CREATE TABLE vnc_mosaic_item (
    id          TEXT PRIMARY KEY,
    mosaic_id   TEXT    NOT NULL REFERENCES vnc_mosaic(id) ON DELETE CASCADE,
    desktop_id  TEXT    NOT NULL REFERENCES vnc_desktop(id) ON DELETE CASCADE,
    position    INTEGER NOT NULL,
    UNIQUE (mosaic_id, desktop_id)
);
CREATE INDEX vnc_mosaic_item_mosaic ON vnc_mosaic_item(mosaic_id, position);
