/**
 * Typed contract between the Vue interface and the Rust backend.
 *
 * - Types in `../bindings` are generated from Rust (`cargo test` regenerates them).
 * - Command arguments are camelCase here; Tauri maps them to the snake_case
 *   parameters of the Rust commands.
 * - Every command rejects with an `ErrorPayload` `{ code, detail }`; show the
 *   text from vue-i18n using `code` (see `errorCodes` below).
 * - Secrets (passwords, private keys, tokens) only travel from the interface to
 *   Rust when the user types them; Rust never returns them.
 */
import { Channel, invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { WorkspaceLayout, SavedWorkspace } from "../bindings";

import type { AgentKey } from "../bindings/AgentKey";
import type { AppInfo } from "../bindings/AppInfo";
import type { AppSettings } from "../bindings/AppSettings";
import type { RestoreMode } from "../bindings/RestoreMode";
import type { MinecraftServerView } from "../bindings/MinecraftServerView";
import type { MinecraftServerInput } from "../bindings/MinecraftServerInput";
import type { MinecraftStatus } from "../bindings/MinecraftStatus";
import type { VncClosed } from "../bindings/VncClosed";
import type { VncDesktopInput } from "../bindings/VncDesktopInput";
import type { VncDesktopView } from "../bindings/VncDesktopView";
import type { VncMosaic } from "../bindings/VncMosaic";
import type { VncMosaicInput } from "../bindings/VncMosaicInput";
import type { ServerStats } from "../bindings/ServerStats";
import type { SystemUnit } from "../bindings/SystemUnit";
import type { UnitAction } from "../bindings/UnitAction";
import type { LogFavorite } from "../bindings/LogFavorite";
import type { LogFavoriteInput } from "../bindings/LogFavoriteInput";
import type { DockerAction } from "../bindings/DockerAction";
import type { DockerContainer } from "../bindings/DockerContainer";
import type { DockerOverview } from "../bindings/DockerOverview";
import type { DockerStats } from "../bindings/DockerStats";
import type { AuditEntry } from "../bindings/AuditEntry";
import type { AuditFilter } from "../bindings/AuditFilter";
import type { EditorFile } from "../bindings/EditorFile";
import type { LogSource } from "../bindings/LogSource";
import type { LogStreamEnd } from "../bindings/LogStreamEnd";
import type { SaveOutcome } from "../bindings/SaveOutcome";
import type { SudoStatus } from "../bindings/SudoStatus";
import type { ValidateKind } from "../bindings/ValidateKind";
import type { ValidationResult } from "../bindings/ValidationResult";
import type { RestoreOutcome } from "../bindings/RestoreOutcome";
import type { RestorePreview } from "../bindings/RestorePreview";
import type { ConflictStrategy } from "../bindings/ConflictStrategy";
import type { CsvHost } from "../bindings/CsvHost";
import type { CsvParse } from "../bindings/CsvParse";
import type { ErrorPayload } from "../bindings/ErrorPayload";
import type { ExecOutput } from "../bindings/ExecOutput";
import type { Group } from "../bindings/Group";
import type { GroupDeleteMode } from "../bindings/GroupDeleteMode";
import type { GroupInput } from "../bindings/GroupInput";
import type { Host } from "../bindings/Host";
import type { HostInput } from "../bindings/HostInput";
import type { HostKeyInfo } from "../bindings/HostKeyInfo";
import type { HostKeyStatus } from "../bindings/HostKeyStatus";
import type { Identity } from "../bindings/Identity";
import type { IdentityInput } from "../bindings/IdentityInput";
import type { ImportReport } from "../bindings/ImportReport";
import type { KeyAlgorithm } from "../bindings/KeyAlgorithm";
import type { KeyInspect } from "../bindings/KeyInspect";
import type { KnownHost } from "../bindings/KnownHost";
import type { KnownHostsImport } from "../bindings/KnownHostsImport";
import type { OpenedTerminal } from "../bindings/OpenedTerminal";
import type { PickedFile } from "../bindings/PickedFile";
import type { PickedKeyFile } from "../bindings/PickedKeyFile";
import type { PortForward } from "../bindings/PortForward";
import type { PortForwardInput } from "../bindings/PortForwardInput";
import type { PromptAnswer } from "../bindings/PromptAnswer";
import type { Section } from "../bindings/Section";
import type { SshConfigHost } from "../bindings/SshConfigHost";
import type { SshConfigParse } from "../bindings/SshConfigParse";
import type { SshKey } from "../bindings/SshKey";
import type { TerminalExit } from "../bindings/TerminalExit";
import type { TunnelStatus } from "../bindings/TunnelStatus";
import type { VaultStatus } from "../bindings/VaultStatus";
import type { Automation } from "../bindings/Automation";
import type { AutomationInput } from "../bindings/AutomationInput";
import type { AutomationPreview } from "../bindings/AutomationPreview";
import type { AutomationRun } from "../bindings/AutomationRun";
import type { Bookmark } from "../bindings/Bookmark";
import type { ChannelInput } from "../bindings/ChannelInput";
import type { CheckConfig } from "../bindings/CheckConfig";
import type { CheckOutcome } from "../bindings/CheckOutcome";
import type { ConflictDecision } from "../bindings/ConflictDecision";
import type { ConflictInfo } from "../bindings/ConflictInfo";
import type { ConflictPolicy } from "../bindings/ConflictPolicy";
import type { Entry } from "../bindings/Entry";
import type { Monitor } from "../bindings/Monitor";
import type { MonitorDetail } from "../bindings/MonitorDetail";
import type { MonitorEvent } from "../bindings/MonitorEvent";
import type { MonitorInput } from "../bindings/MonitorInput";
import type { MonitorResultEvent } from "../bindings/MonitorResultEvent";
import type { MonitorSummary } from "../bindings/MonitorSummary";
import type { NotificationChannel } from "../bindings/NotificationChannel";
import type { RunFinished } from "../bindings/RunFinished";
import type { RunHost } from "../bindings/RunHost";
import type { RunHostStatus } from "../bindings/RunHostStatus";
import type { RunOutput } from "../bindings/RunOutput";
import type { ServerProblems } from "../bindings/ServerProblems";
import type { Snippet } from "../bindings/Snippet";
import type { SnippetInput } from "../bindings/SnippetInput";
import type { Step } from "../bindings/Step";
import type { Targets } from "../bindings/Targets";
import type { TransferEvent } from "../bindings/TransferEvent";
import type { TransferLog } from "../bindings/TransferLog";
import type { UpdateInfo } from "../bindings/UpdateInfo";
import type { ZabbixLink } from "../bindings/ZabbixLink";
import type { ZabbixServer } from "../bindings/ZabbixServer";
import type { ZabbixServerInput } from "../bindings/ZabbixServerInput";
import type { ZHost } from "../bindings/ZHost";
import type { ZItem } from "../bindings/ZItem";
import type { ZProblemUpdate, ZUpdateResult } from "../bindings";
import type { ZPoint } from "../bindings/ZPoint";

export type * from "../bindings/index";

/** Error codes the backend can return (translate each one in vue-i18n). */
export const errorCodes = [
  "db", "migrate", "wrong_password", "vault", "json", "not_found", "locked", "vault_missing",
  "vault_exists", "invalid", "weak_password", "keyring", "cancelled", "no_key", "jump_depth",
  "ssh", "ssh_auth_failed", "ssh_host_key_rejected", "ssh_agent_unavailable", "ssh_timeout",
  "ssh_key", "ssh_io", "ssh_closed", "local_terminal", "clipboard", "io", "import", "too_large",
  "deploy_failed", "key", "sftp", "invalid_cron", "no_targets", "automation_busy", "channel_failed", "update",
  "zabbix_http", "zabbix_status", "zabbix_api", "zabbix_decode", "zabbix_version", "zabbix_token", "busy", "backup_invalid", "backup_newer", "unsaved_changes", "changed", "host_changed", "docker_missing", "docker_denied",
  "docker_command", "docker_shell_needs_access", "stats_unsupported", "stats_failed", "systemd_missing", "system_command", "confirm_required", "rcon_io",
  "rcon_auth", "rcon_timeout", "rcon_protocol", "rcon_too_long", "rcon_password_required", "sudo_password_required", "sudo_wrong_password",
  "sudo_denied", "sudo_command", "permission_denied", "large_file", "binary_file",
  "vnc_io", "vnc_timeout", "vnc_protocol", "vnc_auth", "vnc_password_required", "vnc_unsupported_auth",
  "vnc_refused", "vnc_too_many", "vnc_closed",
] as const;
export type ErrorCode = (typeof errorCodes)[number];

export function isBackendError(e: unknown): e is ErrorPayload {
  return typeof e === "object" && e !== null && "code" in e && "detail" in e;
}

/**
 * Reports an error to the log, which only keeps it with Settings → Debug on.
 * Never pass arguments of a command: they can carry secrets.
 */
export function logError(source: string, error: unknown) {
  const text = isBackendError(error)
    ? `${error.code}: ${error.detail}`
    : error instanceof Error ? `${error.name}: ${error.message}` : String(error);
  // Tauri quotes the rejected value when an argument has the wrong type.
  const safe = text.startsWith("invalid args") ? "invalid args" : text;
  void invoke("app_log", { message: `${source}: ${safe}` }).catch(() => {});
}

async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  const started = performance.now();
  try {
    return await invoke<T>(cmd, args);
  } catch (error) {
    logError(`${cmd} failed after ${Math.round(performance.now() - started)} ms`, error);
    throw error;
  }
}

export const session = {
  last: () => call<WorkspaceLayout | null>('session_last'),
  save: (layout: WorkspaceLayout) => call<void>('session_save', { layout }),
};
export const workspaces = {
  list: () => call<SavedWorkspace[]>('workspace_list'),
  save: (id: string | null, name: string, layout: WorkspaceLayout) => call<void>('workspace_save', { id, name, layout }),
  remove: (id: string) => call<void>('workspace_delete', { id }),
};

// ------------------------------------------------------------------ vault & app

export const vault = {
  status: () => call<VaultStatus>("vault_status"),
  /** Master password must have at least 8 characters. */
  create: (password: string, remember: boolean) => call<VaultStatus>("vault_create", { password, remember }),
  unlock: (password: string, remember: boolean) => call<VaultStatus>("vault_unlock", { password, remember }),
  lock: () => call<void>("vault_lock"),
  changePassword: (current: string, next: string) => call<void>("vault_change_password", { current, new: next }),
  /** Report user activity for auto-lock; throttle to about once every 30 s. */
  touch: () => call<void>("vault_touch"),
};

/** Encrypted vault backups (`.kiitosbak`, ADR 0009). */
export const backup = {
  /** Backup password: at least 12 characters. Saves where the user chooses; `null` if cancelled. Needs an unlocked vault. */
  create: (password: string) => call<string | null>("backup_create", { password }),
  /** Choose a backup file to restore; returns its name, `null` if cancelled. Works without a vault. */
  pick: () => call<string | null>("backup_pick"),
  /** Decrypts the chosen file (`wrong_password`, `backup_invalid`, `backup_newer`) and compares it with the current vault. */
  unlock: (password: string) => call<RestorePreview>("backup_unlock", { password }),
  /**
   * `replace`: needs the current master password (or a new one, 8+ characters, when there is no vault);
   * the current database is copied first and the app restarts (`restart: true`).
   * `merge`: needs an unlocked vault; adds what is missing and returns a report.
   */
  restore: (mode: RestoreMode, masterPassword: string | null) =>
    call<RestoreOutcome>("backup_restore", { mode, masterPassword }),
  /** Forget the chosen file and delete the decrypted copy. */
  cancel: () => call<void>("backup_cancel"),
};

export const app = {
  info: () => call<AppInfo>("app_info"),
  /** Tell the backend whether unsaved editor text is open (quitting then asks first). */
  setUnsaved: (value: boolean) => call<void>("app_set_unsaved", { value }),
  /** Quit after the user confirmed discarding unsaved text. */
  quit: () => call<void>("app_quit"),
  diagnostics: () => call<string>("app_diagnostics"),
  /** Saves the logs of the last days where the user chooses; `null` if cancelled. */
  saveDiagnostics: () => call<string | null>("app_diagnostics_save"),
  /** System clipboard; the one of the WebView only works right after a click. */
  copy: (text: string) => call<void>("clipboard_write", { text }),
  systemLocale: () => call<string | null>("system_locale"),
  getSettings: () => call<AppSettings>("settings_get"),
  saveSettings: (value: AppSettings) => call<AppSettings>("settings_save", { value }),
  /** Answer a prompt raised by `onHostKeyPrompt` or `onCredentialPrompt`. */
  answerPrompt: (requestId: string, answer: PromptAnswer) => call<void>("prompt_answer", { requestId, answer }),
};

// ------------------------------------------------------------------ hosts

export const hosts = {
  list: () => call<Host[]>("hosts_list"),
  get: (id: string) => call<Host>("host_get", { id }),
  /** `id = null` creates. `input.password` = new password, `clearPassword` removes it. */
  save: (id: string | null, input: HostInput) => call<Host>("host_save", { id, input }),
  remove: (id: string) => call<void>("host_delete", { id }),
  setFavorite: (id: string, favorite: boolean) => call<void>("host_set_favorite", { id, favorite }),
  move: (ids: string[], groupId: string | null) => call<void>("hosts_move", { ids, groupId }),
  duplicate: (id: string) => call<Host>("host_duplicate", { id }),
  /** Connects and runs `uname -sr`; returns its output. */
  testConnection: (hostId: string) => call<string>("host_test_connection", { hostId }),
  exec: (hostId: string, command: string) => call<ExecOutput>("host_exec", { hostId, command }),
};

export const groups = {
  list: () => call<Group[]>("groups_list"),
  save: (id: string | null, input: GroupInput) => call<Group>("group_save", { id, input }),
  remove: (id: string, mode: GroupDeleteMode) => call<void>("group_delete", { id, mode }),
};

export const tags = { list: () => call<string[]>("tags_list") };

export const identities = {
  list: () => call<Identity[]>("identities_list"),
  save: (id: string | null, input: IdentityInput) => call<Identity>("identity_save", { id, input }),
  remove: (id: string) => call<void>("identity_delete", { id }),
};

export const forwards = {
  list: (hostId: string | null = null) => call<PortForward[]>("forwards_list", { hostId }),
  save: (id: string | null, input: PortForwardInput) => call<PortForward>("forward_save", { id, input }),
  remove: (id: string) => call<void>("forward_delete", { id }),
  start: (forwardId: string) => call<void>("tunnel_start", { forwardId }),
  stop: (forwardId: string) => call<void>("tunnel_stop", { forwardId }),
  /** Starts the host's forwards marked `auto_start`; returns their ids. */
  autostart: (hostId: string) => call<string[]>("tunnels_autostart", { hostId }),
  status: () => call<TunnelStatus[]>("tunnels_status"),
};

export const knownHosts = {
  list: () => call<KnownHost[]>("known_hosts_list"),
  remove: (id: string) => call<void>("known_host_delete", { id }),
};

// ------------------------------------------------------------------ terminal

export interface TerminalHandle extends OpenedTerminal {
  write: (data: string) => Promise<void>;
  resize: (cols: number, rows: number) => Promise<void>;
  close: () => Promise<void>;
}

function handle(opened: OpenedTerminal): TerminalHandle {
  const sessionId = opened.session_id;
  return {
    ...opened,
    write: (data) => call("terminal_write", { sessionId, data }),
    resize: (cols, rows) => call("terminal_resize", { sessionId, cols, rows }),
    close: () => call("terminal_close", { sessionId }),
  };
}

/** Raw output bytes for a session; feed them to xterm.js with `term.write(bytes)`. */
export type OutputHandler = (bytes: Uint8Array) => void;

function outputChannel(onOutput: OutputHandler) {
  const ch = new Channel<ArrayBuffer>();
  ch.onmessage = (msg) => onOutput(new Uint8Array(msg));
  return ch;
}

export const terminal = {
  /** May raise host-key and credential prompts while connecting. */
  openSsh: async (hostId: string, cols: number, rows: number, onOutput: OutputHandler) =>
    handle(await call<OpenedTerminal>("terminal_open_ssh", { hostId, cols, rows, onOutput: outputChannel(onOutput) })),
  /** `program = null` uses the configured or default shell. */
  openLocal: async (program: string | null, cols: number, rows: number, onOutput: OutputHandler) =>
    handle(await call<OpenedTerminal>("terminal_open_local", { program, cols, rows, onOutput: outputChannel(onOutput) })),
  /**
   * Shell inside a container (bash, else sh). With sudo it needs NOPASSWD:
   * otherwise `docker_shell_needs_access`.
   */
  openDocker: async (hostId: string, container: string, sudo: boolean, cols: number, rows: number, onOutput: OutputHandler) =>
    handle(await call<OpenedTerminal>("terminal_open_docker", { hostId, container, sudo, cols, rows, onOutput: outputChannel(onOutput) })),
  /** Broadcast mode: same input to several sessions. */
  broadcast: (sessionIds: string[], data: string) => call<void>("terminal_broadcast", { sessionIds, data }),
  /** Host ids with an open SSH terminal. */
  sessions: () => call<string[]>("terminal_sessions"),
};

// ------------------------------------------------------------------ import / export

export const portable = {
  /** Opens a save dialog; returns the written path or null if cancelled. */
  exportToFile: (sections: Section[]) => call<string | null>("export_to_file", { sections }),
  /** Opens a file dialog (`kiitos` = JSON, `csv`); null if cancelled. */
  pickFile: (kind: "kiitos" | "csv") => call<PickedFile | null>("import_pick_file", { kind }),
  /** `dryRun = true` returns the preview without changing anything. */
  importKiitos: (text: string, strategy: ConflictStrategy, dryRun: boolean) =>
    call<ImportReport>("import_kiitos", { text, strategy, dryRun }),
  /** `pick = false` reads `~/.ssh/config`; `true` asks for a file. */
  readSshConfig: (pick: boolean) => call<SshConfigParse | null>("import_ssh_config_read", { pick }),
  /** May raise passphrase prompts when `importKeys` is true. */
  applySshConfig: (hosts: SshConfigHost[], importKeys: boolean, groupId: string | null) =>
    call<ImportReport>("import_ssh_config_apply", { hosts, importKeys, groupId }),
  csvTemplate: () => call<string>("csv_template"),
  saveCsvTemplate: () => call<string | null>("csv_template_save"),
  parseCsv: (text: string) => call<CsvParse>("import_csv_parse", { text }),
  applyCsv: (hosts: CsvHost[], strategy: ConflictStrategy) => call<ImportReport>("import_csv_apply", { hosts, strategy }),
  /** `pick = false` reads `~/.ssh/known_hosts`. */
  importKnownHosts: (pick: boolean) => call<KnownHostsImport | null>("import_known_hosts", { pick }),
};

// ------------------------------------------------------------------ keys

export const keys = {
  list: () => call<SshKey[]>("keys_list"),
  generate: (name: string, algorithm: KeyAlgorithm, comment: string) =>
    call<SshKey>("key_generate", { name, algorithm, comment }),
  /**
   * Validates a key: pasted `text`, or a file picked with `pickFile` (pass its
   * `token` and an empty text; the file contents never reach the interface).
   * `needs_passphrase` means ask for it and call again.
   */
  inspect: (text: string, passphrase: string | null, fileToken: string | null = null) =>
    call<KeyInspect>("key_inspect", { text, passphrase, fileToken }),
  import: (name: string, text: string, passphrase: string | null, keepPassphrase: boolean, fileToken: string | null = null) =>
    call<SshKey>("key_import", { name, text, passphrase, keepPassphrase, fileToken }),
  /** Opens a file dialog; returns a token and the file name (not its contents). */
  pickFile: () => call<PickedKeyFile | null>("key_pick_file"),
  /** Discards a picked file when the import is cancelled (also done on lock). */
  forgetFile: (token: string) => call<void>("key_forget_file", { token }),
  rename: (id: string, name: string) => call<SshKey>("key_rename", { id, name }),
  remove: (id: string) => call<void>("key_delete", { id }),
  /** Re-checks the master password, then opens a save dialog. */
  exportPrivate: (id: string, masterPassword: string, passphrase: string | null) =>
    call<string | null>("key_export_private", { id, masterPassword, passphrase }),
  exportPublic: (id: string) => call<string | null>("key_export_public", { id }),
  deploy: (keyId: string, hostId: string) => call<void>("key_deploy", { keyId, hostId }),
  agentKeys: () => call<AgentKey[]>("agent_keys"),
};


// ------------------------------------------------------------------ sftp

/** Endpoint id: `"local"` for this computer or a host id. */
export type EndpointId = "local" | string;

/**
 * Actions on servers (ADR 0010). Any command with `sudo: true` can fail with
 * `sudo_password_required` (ask once, then `server.sudoSetPassword` and retry),
 * `sudo_wrong_password` or `sudo_denied`.
 */
export const server = {
  /** Whether sudo needs a password on the host and whether it can run now. */
  sudoStatus: (hostId: string) => call<SudoStatus>("sudo_status", { hostId }),
  /** Checks the password on the host and keeps it until the vault locks; `remember` stores it in the vault. */
  sudoSetPassword: (hostId: string, password: string, remember: boolean) =>
    call<void>("sudo_set_password", { hostId, password, remember }),
  sudoForget: (hostId: string) => call<void>("sudo_forget", { hostId }),
  /** Local action log, newest first. */
  auditList: (filter: AuditFilter) => call<AuditEntry[]>("audit_list", { filter }),
};

/** Live logs (journalctl, files, Docker): raw bytes like the terminal; the end comes as `events.onLogStreamEnd`. */
export const logs = {
  start: (hostId: string, source: LogSource, lines: number, onOutput: OutputHandler) =>
    call<string>("log_stream_start", { hostId, source, lines, onOutput: outputChannel(onOutput) }),
  stop: (streamId: string) => call<void>("log_stream_stop", { streamId }),
  /** Stops every stream (called when the interface loads: no orphans from a previous page). */
  stopAll: () => call<void>("log_stream_stop_all"),
};

/**
 * Remote (or local, endpoint "local") file editor. Save the text exactly as it
 * should be written (keep `line_ending`).
 */
export const editor = {
  /** Errors: `permission_denied` (offer sudo), `large_file` (detail = size; retry with allowLarge), `binary_file`, `not_found`. */
  open: (endpointId: string, path: string, sudo: boolean, allowLarge: boolean) =>
    call<EditorFile>("editor_open", { endpointId, path, sudo, allowLarge }),
  /** Conflict (file changed since opened) → nothing written; show a diff, then retry with `force` or reopen. */
  save: (
    endpointId: string, path: string, content: string, expectedHash: string,
    opts: { backup: boolean; sudo: boolean; force: boolean },
    /** `file.destination` from open: refused with `host_changed` if the host now points elsewhere. */
    expectedDestination = "",
  ) => call<SaveOutcome>("editor_save", { endpointId, path, content, expectedHash, expectedDestination, ...opts }),
  /** Puts `<path>.bak` back (e.g. after a failed validation). */
  /** Refused with `changed` if the file no longer has `expectedHash` (someone updated it). */
  restoreBackup: (endpointId: string, path: string, sudo: boolean, expectedHash: string, expectedDestination = "") =>
    call<EditorFile>("editor_restore_backup", { endpointId, path, sudo, expectedHash, expectedDestination }),
  /** `nginx -t`, `sshd -t -f`, `docker compose config -q` on the host. */
  validate: (endpointId: string, path: string, kind: ValidateKind, sudo: boolean) =>
    call<ValidationResult>("editor_validate", { endpointId, path, kind, sudo }),
};

/**
 * Docker on a host (docs/modulos/docker.md). `sudo: true` when `overview` reported
 * `needs_sudo` (the sudo prompt flow applies). Changes are recorded in the
 * action log. Logs: `logs.start(hostId, { kind: "docker", container, sudo }, …)`.
 */
export const docker = {
  /** All containers (stopped too) with their Compose labels; `available: false` without Docker. */
  overview: (hostId: string, sudo: boolean) => call<DockerOverview>("docker_overview", { hostId, sudo }),
  /** One CPU/memory sample of running containers (poll ~5 s while visible). */
  stats: (hostId: string, sudo: boolean) => call<DockerStats[]>("docker_stats", { hostId, sudo }),
  containerAction: (hostId: string, container: string, action: DockerAction, sudo: boolean) =>
    call<void>("docker_container_action", { hostId, container, action, sudo }),
  /** Whole Compose project by name (`docker compose -p <name> start|stop|restart`). */
  projectAction: (hostId: string, project: string, action: DockerAction, sudo: boolean) =>
    call<void>("docker_project_action", { hostId, project, action, sudo }),
  /** `pull` then `up -d` in the project folder; output streams like logs; end via `events.onLogStreamEnd`. Stop with `logs.stop`. */
  composeUpdate: (
    hostId: string, project: string, workingDir: string, configFiles: string[], sudo: boolean, onOutput: OutputHandler,
  ) => call<string>("docker_compose_update", { hostId, project, workingDir, configFiles, sudo, onOutput: outputChannel(onOutput) }),
};

/**
 * Sistema module (docs/modulos/sistema.md): systemd services and saved log files. Unit
 * actions run through sudo (prompt flow applies) and go to the action log.
 * Live logs: `logs.start(hostId, { kind: "journal", unit, priority, sudo } | { kind: "file", path, sudo }, …)`.
 */
export const system = {
  stats: (hostId: string, onlyConnected = false) => call<ServerStats | null>("system_stats", { hostId, onlyConnected }),
  /** Every service (loaded with state + installed-but-not-loaded); `systemd_missing` without systemctl. */
  units: (hostId: string) => call<SystemUnit[]>("system_units", { hostId }),
  /** `systemctl status` text of a unit. */
  unitStatus: (hostId: string, unit: string) => call<string>("system_unit_status", { hostId, unit }),
  /**
   * start/stop/restart/reload/enable/disable. For a `critical` unit, stop, restart and disable
   * need `confirm` = the unit name typed by the user (else `confirm_required`).
   */
  unitAction: (hostId: string, unit: string, action: UnitAction, confirm: string | null) =>
    call<void>("system_unit_action", { hostId, unit, action, confirm }),
  /** Log files saved for a host (absolute paths). */
  logFavorites: (hostId: string) => call<LogFavorite[]>("log_favorites", { hostId }),
  saveLogFavorite: (hostId: string, input: LogFavoriteInput) => call<LogFavorite>("log_favorite_save", { hostId, input }),
  deleteLogFavorite: (id: string) => call<void>("log_favorite_delete", { id }),
};

/**
 * Minecraft console over RCON (docs/modulos/minecraft.md). `mode: "ssh"` tunnels to
 * `rcon_host:rcon_port` through the host (RCON never exposed); `"direct"`
 * connects to that address. The password lives in the vault. Follow
 * `log_file` with `logs.start(hostId, { kind: "file", path: log_file, sudo: log_sudo }, …)`.
 */
export const minecraft = {
  list: () => call<MinecraftServerView[]>("mc_list"),
  /** `input.password`: new RCON password, `null` keeps the current one. */
  save: (id: string | null, input: MinecraftServerInput) => call<MinecraftServerView>("mc_save", { id, input }),
  remove: (id: string) => call<void>("mc_delete", { id }),
  /** Answer text with Minecraft colour codes (§x). Recorded in the action log (command name only) and history (unless it looks secret). */
  command: (serverId: string, command: string) => call<string>("mc_command", { serverId, command }),
  /** Players and TPS/MSPT (poll ~10 s only while the console is open; not recorded). */
  status: (serverId: string) => call<MinecraftStatus>("mc_status", { serverId }),
  /** Oldest first. */
  history: (serverId: string) => call<string[]>("mc_history", { serverId }),
  clearHistory: (serverId: string) => call<void>("mc_history_clear", { serverId }),
  /** Command names from the server's `help` (plugins included); `refresh` reads them again. */
  completions: (serverId: string, refresh: boolean) => call<string[]>("mc_completions", { serverId, refresh }),
};

/**
 * Remote desktops over VNC (docs/modulos/escritorios.md, ADR 0011). `mode: "ssh"`
 * reaches `vnc_host:vnc_port` through the host's SSH connection (the VNC
 * port is never exposed); `"direct"` connects over TCP. Rust authenticates
 * with the server: the password never reaches the interface.
 */
export const vnc = {
  list: () => call<VncDesktopView[]>("vnc_list"),
  /** `input.password`: `null` keeps the current one, `""` removes it (max 8 characters). */
  save: (id: string | null, input: VncDesktopInput) => call<VncDesktopView>("vnc_save", { id, input }),
  remove: (id: string) => call<void>("vnc_delete", { id }),
  mosaics: () => call<VncMosaic[]>("vnc_mosaic_list"),
  /** `columns = 0`: automatic grid. At most 16 desktops; order = `desktops`. */
  saveMosaic: (id: string | null, input: VncMosaicInput) => call<VncMosaic>("vnc_mosaic_save", { id, input }),
  removeMosaic: (id: string) => call<void>("vnc_mosaic_delete", { id }),
  /**
   * Connects to a desktop and returns a channel for noVNC:
   * `new RFB(target, await vnc.connect(id))`. Connection and authentication
   * errors (`vnc_auth`, `vnc_timeout`…) reject here, before noVNC starts.
   * Always call `channel.close()` when the view goes away.
   */
  connect: (desktopId: string) => VncChannel.open(desktopId),
  /** Closes every session (leaving the module). */
  closeAll: () => call<void>("vnc_close_all"),
  /** Asks where to save the PNG (native dialog); `null` when cancelled. */
  saveScreenshot: (name: string, png: Uint8Array) =>
    call<string | null>("vnc_save_screenshot", { name, png: Array.from(png) }),
};

/**
 * The WebSocket-like object noVNC accepts instead of a URL (`send`,
 * `close`, `binaryType`, `onopen`, `onmessage`, `onclose`, `onerror`,
 * `protocol`, `readyState`), carried over Tauri IPC.
 */
/** Largest `vnc_send` payload the backend accepts. */
const VNC_MAX_MESSAGE = 256 * 1024;
/** Bytes waiting to be sent before the session is given up (server not reading). */
const VNC_MAX_OUTBOX = 4 * 1024 * 1024;

export class VncChannel {
  binaryType = "arraybuffer";
  protocol = "";
  readyState: "connecting" | "open" | "closing" | "closed" = "connecting";
  onopen: ((e: Event) => void) | null = null;
  onmessage: ((e: MessageEvent) => void) | null = null;
  onclose: ((e: CloseEvent) => void) | null = null;
  onerror: ((e: Event) => void) | null = null;
  /** Why the session ended, when it ended with an error. */
  closeCode: string | null = null;
  closeMessage: string | null = null;

  private sessionId = "";
  private seq = 0;
  private early: ArrayBuffer[] = [];
  private unlisten: UnlistenFn | null = null;
  /** Closes heard before `vnc_open` returned the session id. */
  private closedBeforeId = new Map<string, VncClosed>();
  /** Outgoing bytes not yet handed to Rust; one `vnc_send` in flight at a time. */
  private outbox: Uint8Array[] = [];
  private outboxBytes = 0;
  private consumed = 0;
  private ackTimer: ReturnType<typeof setTimeout> | null = null;
  private sending = false;

  private constructor() {}

  static async open(desktopId: string): Promise<VncChannel> {
    const ch = new VncChannel();
    const data = new Channel<ArrayBuffer>();
    data.onmessage = (msg) => ch.receive(msg);
    ch.unlisten = await listen<VncClosed>("vnc://closed", (e) => {
      if (!ch.sessionId) ch.closedBeforeId.set(e.payload.session_id, e.payload);
      else if (e.payload.session_id === ch.sessionId) ch.ended(e.payload.code, e.payload.message);
    });
    try {
      ch.sessionId = await call<string>("vnc_open", { desktopId, onData: data });
    } catch (e) {
      ch.unlisten?.();
      throw e;
    }
    // The session may have ended before its id reached us.
    const early = ch.closedBeforeId.get(ch.sessionId);
    ch.closedBeforeId.clear();
    if (early) {
      ch.ended(early.code ?? "vnc_closed", early.message ?? "the session ended while opening");
      throw Object.assign(new Error(ch.closeMessage ?? "closed"), { code: ch.closeCode });
    }
    // noVNC attaches its handlers after construction: open on the next tick.
    setTimeout(() => {
      if (ch.readyState !== "connecting") return;
      ch.readyState = "open";
      ch.onopen?.(new Event("open"));
      for (const b of ch.early.splice(0)) ch.deliver(b);
    }, 0);
    return ch;
  }

  private receive(buf: ArrayBuffer) {
    if (this.readyState === "connecting") this.early.push(buf);
    else if (this.readyState === "open") this.deliver(buf);
  }

  private deliver(buf: ArrayBuffer) {
    this.onmessage?.(new MessageEvent("message", { data: buf }));
    // Flow control: tell Rust what was consumed (batched, ~every 1 MiB or
    // on the next tick), so it keeps reading from the server.
    this.consumed += buf.byteLength;
    if (this.consumed >= 1024 * 1024) this.ack();
    else if (!this.ackTimer) this.ackTimer = setTimeout(() => this.ack(), 0);
  }

  private ack() {
    if (this.ackTimer) clearTimeout(this.ackTimer);
    this.ackTimer = null;
    const bytes = this.consumed;
    this.consumed = 0;
    if (bytes && this.readyState === "open") {
      call<void>("vnc_ack", { sessionId: this.sessionId, bytes }).catch(() => {});
    }
  }

  send(data: ArrayBuffer | Uint8Array) {
    if (this.readyState !== "open") return;
    // Copied: noVNC reuses its send buffer.
    const bytes = new Uint8Array(data instanceof Uint8Array ? data : new Uint8Array(data));
    // A server that stopped reading: past the cap the session ends instead
    // of growing memory without bound.
    if (this.outboxBytes + bytes.length > VNC_MAX_OUTBOX) {
      this.outbox = [];
      this.outboxBytes = 0;
      call<void>("vnc_close", { sessionId: this.sessionId }).catch(() => {});
      this.ended("vnc_closed", "the VNC server stopped reading");
      return;
    }
    this.outbox.push(bytes);
    this.outboxBytes += bytes.length;
    void this.flush();
  }

  /** Sends queued bytes one IPC call at a time, merged up to 256 KiB, so the
   *  backend's bounded queue really bounds memory (backpressure). */
  private async flush() {
    if (this.sending) return;
    this.sending = true;
    try {
      while (this.outbox.length && this.readyState === "open") {
        const parts: Uint8Array[] = [];
        let size = 0;
        while (this.outbox.length && size + this.outbox[0].length <= VNC_MAX_MESSAGE) {
          const p = this.outbox.shift()!;
          parts.push(p);
          size += p.length;
          this.outboxBytes -= p.length;
        }
        if (!parts.length) {
          // A single message larger than the limit: send it in pieces.
          const big = this.outbox.shift()!;
          this.outboxBytes -= big.length;
          const pieces: Uint8Array[] = [];
          for (let i = 0; i < big.length; i += VNC_MAX_MESSAGE) pieces.push(big.subarray(i, i + VNC_MAX_MESSAGE));
          this.outbox.unshift(...pieces);
          this.outboxBytes += big.length;
          continue;
        }
        const merged = new Uint8Array(size);
        let at = 0;
        for (const p of parts) { merged.set(p, at); at += p.length; }
        const seq = this.seq++;
        try {
          await call<void>("vnc_send", { sessionId: this.sessionId, seq, data: Array.from(merged) });
        } catch (e) {
          // The sequence now has a gap the backend can never fill: end the
          // session visibly (closing it in Rust too) instead of stalling.
          this.outbox = [];
          this.outboxBytes = 0;
          call<void>("vnc_close", { sessionId: this.sessionId }).catch(() => {});
          const err = e as { code?: string; message?: string };
          this.ended(err.code ?? "vnc_closed", err.message ?? "could not send to the VNC session");
        }
      }
    } finally {
      this.sending = false;
    }
  }

  close() {
    if (this.readyState === "closed" || this.readyState === "closing") return;
    this.readyState = "closing";
    call<void>("vnc_close", { sessionId: this.sessionId }).catch(() => {});
    this.ended(null, null);
  }

  private ended(code: string | null, message: string | null) {
    if (this.readyState === "closed") return;
    this.readyState = "closed";
    this.closeCode = code;
    this.closeMessage = message;
    this.unlisten?.();
    this.unlisten = null;
    if (code) this.onerror?.(new Event("error"));
    this.onclose?.(new CloseEvent("close", { code: code ? 1006 : 1000, reason: message ?? "", wasClean: !code }));
  }
}

export const sftp = {
  home: (endpointId: EndpointId) => call<string>("sftp_home", { endpointId }),
  list: (endpointId: EndpointId, path: string) => call<Entry[]>("sftp_list", { endpointId, path }),
  stat: (endpointId: EndpointId, path: string) => call<Entry | null>("sftp_stat", { endpointId, path }),
  mkdir: (endpointId: EndpointId, path: string) => call<void>("sftp_mkdir", { endpointId, path }),
  rename: (endpointId: EndpointId, from: string, to: string) => call<void>("sftp_rename", { endpointId, from, to }),
  /** Deletes files or folders recursively (confirm first, naming the objects). */
  remove: (endpointId: EndpointId, paths: string[]) => call<void>("sftp_remove", { endpointId, paths }),
  /** `mode` as number, e.g. 0o644 = 420. Not available for local paths on Windows. */
  chmod: (endpointId: EndpointId, path: string, mode: number) => call<void>("sftp_chmod", { endpointId, path, mode }),
  /** Queues copies into `destDir`; progress arrives through `events.onTransfer`. Remote→remote goes through this computer. */
  transfer: (sourceId: EndpointId, sourcePaths: string[], destId: EndpointId, destDir: string, policy: ConflictPolicy) =>
    call<string[]>("sftp_transfer", { sourceId, sourcePaths, destId, destDir, policy }),
  pause: (transferId: string, paused: boolean) => call<void>("sftp_pause", { transferId, paused }),
  pauseAll: (paused: boolean) => call<void>("sftp_pause_all", { paused }),
  cancel: (transferId: string) => call<void>("sftp_cancel", { transferId }),
  /** Transfers queued or running (status bar). */
  active: () => call<number>("sftp_active"),
  close: (endpointId: EndpointId) => call<void>("sftp_close", { endpointId }),
  history: (limit?: number) => call<TransferLog[]>("sftp_history", { limit: limit ?? null }),
  bookmarks: (endpointId: EndpointId) => call<Bookmark[]>("bookmarks_list", { endpointId }),
  addBookmark: (endpointId: EndpointId, path: string, name: string) => call<Bookmark>("bookmark_add", { endpointId, path, name }),
  removeBookmark: (id: string) => call<void>("bookmark_delete", { id }),
};

// ------------------------------------------------------------------ monitoring

/**
 * Monitor form: `input.config` is a `CheckConfig`. Secret fields inside it
 * (SNMP `community`, database `password`, HTTP `headers`) are moved to the
 * vault by the backend; when editing, leave them empty to keep the stored
 * value (`monitor.has_secret`), or set `clearSecret` to remove it.
 * `interval_secs` ≥ 10.
 */
export const monitors = {
  list: () => call<MonitorSummary[]>("monitors_list"),
  /** `days`: 1, 7, 30, 90 or 365. */
  detail: (id: string, days: number) => call<MonitorDetail>("monitor_detail", { id, days }),
  save: (id: string | null, input: MonitorInput) => call<Monitor>("monitor_save", { id, input }),
  remove: (id: string) => call<void>("monitor_delete", { id }),
  setEnabled: (id: string, enabled: boolean) => call<void>("monitor_set_enabled", { id, enabled }),
  /** Silences alerts for `minutes` (0 clears the maintenance window). */
  maintenance: (id: string, minutes: number) => call<void>("monitor_maintenance", { id, minutes }),
  checkNow: (id: string) => call<CheckOutcome | null>("monitor_check_now", { id }),
  /** Runs a config once without saving (form "Probar"). */
  test: (config: CheckConfig, timeoutSecs: number) => call<CheckOutcome>("monitor_test", { config, timeoutSecs }),
  events: (limit?: number) => call<MonitorEvent[]>("monitor_events", { limit: limit ?? null }),
};

/** Alert channels: `native`, `webhook` (secret = URL), `telegram` (secret = bot token, config `{ chat_id }`). */
export const channels = {
  list: () => call<NotificationChannel[]>("channels_list"),
  save: (id: string | null, input: ChannelInput) => call<NotificationChannel>("channel_save", { id, input }),
  remove: (id: string) => call<void>("channel_delete", { id }),
  test: (id: string) => call<void>("channel_test", { id }),
};

// ------------------------------------------------------------------ zabbix

export const zabbix = {
  servers: () => call<ZabbixServer[]>("zabbix_servers_list"),
  /** Validates URL, version (7.0+) and token before saving. `token = null` keeps the stored one. */
  saveServer: (id: string | null, input: ZabbixServerInput) => call<ZabbixServer>("zabbix_server_save", { id, input }),
  removeServer: (id: string) => call<void>("zabbix_server_delete", { id }),
  /** Problems per server; a failing server reports `ok = false` with `error`. */
  problems: (refresh: boolean) => call<ServerProblems[]>("zabbix_problems", { refresh }),
  hostProblems: (hostId: string) => call<ServerProblems[]>("zabbix_host_problems", { hostId }),
  updateProblems: (serverId: string, eventids: string[], update: ZProblemUpdate) =>
    call<ZUpdateResult>("zabbix_update_problems", { serverId, eventids, update }),
  hosts: (serverId: string) => call<ZHost[]>("zabbix_hosts", { serverId }),
  items: (serverId: string, hostid: string, search: string | null) => call<ZItem[]>("zabbix_items", { serverId, hostid, search }),
  /** `from`/`to` in Unix seconds; history up to 24 h, trends beyond. Only numeric items (value_type 0 or 3). */
  series: (serverId: string, item: { itemid: string; value_type: number }, from: number, to: number) =>
    call<ZPoint[]>("zabbix_series", { serverId, item, from, to }),
  links: () => call<ZabbixLink[]>("zabbix_links_list"),
  /** `zabbixHostid = null` unlinks. */
  setLink: (hostId: string, serverId: string, zabbixHostid: string | null) =>
    call<void>("zabbix_link_set", { hostId, serverId, zabbixHostid }),
  /** Links Kiitos hosts by address or name; returns how many matched. */
  autoLink: (serverId: string) => call<number>("zabbix_auto_link", { serverId }),
};

// ------------------------------------------------------------------ automations

/** Step kinds and config documented in `bindings/Step.ts`. */
export const automations = {
  list: () => call<Automation[]>("automations_list"),
  save: (id: string | null, input: AutomationInput) => call<Automation>("automation_save", { id, input }),
  remove: (id: string) => call<void>("automation_delete", { id }),
  /** Next 3 run times (ms) or error `invalid_cron`. */
  cronPreview: (expr: string) => call<number[]>("cron_preview", { expr }),
  /** Dry run: final hosts and steps with variables resolved. */
  preview: (targets: Targets, steps: Step[], variables: Record<string, string>, schedule: string | null) =>
    call<AutomationPreview>("automation_preview", { targets, steps, variables, schedule }),
  /** Returns the run id; follow it with `events.onRunOutput/onRunHost/onRunFinished`. */
  run: (id: string, variables: Record<string, string>) => call<string>("automation_run", { id, variables }),
  cancel: (runId: string) => call<void>("automation_cancel", { runId }),
  runs: (automationId: string | null, limit?: number) =>
    call<AutomationRun[]>("automation_runs", { automationId, limit: limit ?? null }),
  runHosts: (runId: string) => call<RunHost[]>("automation_run_hosts", { runId }),
};

export const snippets = {
  list: () => call<Snippet[]>("snippets_list"),
  save: (id: string | null, input: SnippetInput) => call<Snippet>("snippet_save", { id, input }),
  remove: (id: string) => call<void>("snippet_delete", { id }),
  /** Replaces `{{name}}` with values (to insert into a terminal). */
  render: (script: string, variables: Record<string, string>) => call<string>("snippet_render", { script, variables }),
};

// ------------------------------------------------------------------ updates

export const updates = {
  /** Checks the channel from settings (`stable`/`beta`); null when up to date. */
  check: () => call<UpdateInfo | null>("update_check"),
  /** Installs the update found by `check` and restarts the app. */
  install: () => call<void>("update_install"),
};

// ------------------------------------------------------------------ events

export interface HostKeyPrompt {
  request_id: string;
  info: HostKeyInfo;
  status: HostKeyStatus;
}

export interface CredentialPrompt {
  request_id: string;
  /** `password` or `passphrase`. */
  what: "password" | "passphrase";
  host_id?: string;
  host: string;
  username: string;
}

export const events = {
  onVaultLocked: (fn: () => void): Promise<UnlistenFn> => listen("vault://locked", () => fn()),
  onVaultUnlocked: (fn: () => void): Promise<UnlistenFn> => listen("vault://unlocked", () => fn()),
  /** Answer with `app.answerPrompt(id, { kind: "host_key", decision })`. */
  onHostKeyPrompt: (fn: (p: HostKeyPrompt) => void): Promise<UnlistenFn> =>
    listen<HostKeyPrompt>("ssh://host-key", (e) => fn(e.payload)),
  /** Answer with `app.answerPrompt(id, { kind: "secret", value, remember })`. */
  onCredentialPrompt: (fn: (p: CredentialPrompt) => void): Promise<UnlistenFn> =>
    listen<CredentialPrompt>("ssh://credential", (e) => fn(e.payload)),
  /** Quitting or closing with unsaved editor text: confirm, then `app.quit()`. */
  onQuitRequested: (fn: () => void): Promise<UnlistenFn> =>
    listen("app://quit-requested", () => fn()),
  onLogStreamEnd: (fn: (e: LogStreamEnd) => void): Promise<UnlistenFn> =>
    listen<LogStreamEnd>("logs://end", (e) => fn(e.payload)),
  onTerminalExit: (fn: (e: TerminalExit) => void): Promise<UnlistenFn> =>
    listen<TerminalExit>("terminal://exit", (e) => fn(e.payload)),
  /** SFTP transfer progress (throttled ~5/s per transfer, final states always). */
  onTransfer: (fn: (e: TransferEvent) => void): Promise<UnlistenFn> =>
    listen<TransferEvent>("sftp://transfer", (e) => fn(e.payload)),
  /** Answer with `app.answerPrompt(id, { kind: "conflict", decision })`. */
  onTransferConflict: (fn: (p: { request_id: string; info: ConflictInfo }) => void): Promise<UnlistenFn> =>
    listen<{ request_id: string; info: ConflictInfo }>("sftp://conflict", (e) => fn(e.payload)),
  /** Every check result; `status = "pending"` means failed and retrying. */
  onMonitorResult: (fn: (e: MonitorResultEvent) => void): Promise<UnlistenFn> =>
    listen<MonitorResultEvent>("monitor://result", (e) => fn(e.payload)),
  /** Problems of one Zabbix server after each background poll. */
  onZabbixProblems: (fn: (e: ServerProblems) => void): Promise<UnlistenFn> =>
    listen<ServerProblems>("zabbix://problems", (e) => fn(e.payload)),
  onRunOutput: (fn: (e: RunOutput) => void): Promise<UnlistenFn> =>
    listen<RunOutput>("automation://output", (e) => fn(e.payload)),
  onRunHost: (fn: (e: RunHostStatus) => void): Promise<UnlistenFn> =>
    listen<RunHostStatus>("automation://host", (e) => fn(e.payload)),
  onRunFinished: (fn: (e: RunFinished) => void): Promise<UnlistenFn> =>
    listen<RunFinished>("automation://run", (e) => fn(e.payload)),
};

/** Kept for exhaustiveness checks in the interface. */
export type { ConflictDecision, DockerContainer };
