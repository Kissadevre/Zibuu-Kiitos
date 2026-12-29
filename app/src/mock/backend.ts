import { createWorkspacesMock } from "./workspaces";
import { createVncMock } from "./vnc";
import { createMinecraftMock } from "./minecraft";
import { createStatsMock } from "./stats";
import { createSystemMock } from "./system";
import { createDockerMock } from "./docker";
import { createEditorMock } from "./editor";
import { createBackupMock } from "./backup";
import { createOperationsMock } from "./operations";
import { uiId } from "../utils/ui";
import { mockIPC } from "@tauri-apps/api/mocks";
import { emit } from "@tauri-apps/api/event";
import type { Channel } from "@tauri-apps/api/core";
import type {
  AppSettings,
  Host,
  Group,
  Identity,
  SshKey,
  PortForward,
  KnownHost,
  TunnelStatus,
  PromptAnswer,
  HostInput,
  GroupInput,
  IdentityInput,
  PortForwardInput,
  ImportReport,
  SshConfigHost,
  CsvHost,
} from "../api";

function clone<T>(value: T): T { return JSON.parse(JSON.stringify(value)) as T }
const settings: AppSettings = {
  stats_interval_secs: 5,
  disabled_modules: [],
  autolock_minutes: 15,
  lock_on_suspend: true,
  remember_on_device: false,
  close_to_tray: true,
  start_with_system: false,
  theme: "system",
  density: "comfortable",
  language: "es",
  agent_path: null,
  update_channel: "stable",
  check_updates: true,
  crash_reports: false,
  debug_logging: false,
  sftp_concurrency: 3,
  sftp_show_hidden: false,
  monitor_concurrency: 8,
  check_retention_days: 30,
  rollup_retention_days: 365,
  onboarding_done: false,
  terminal: {
    font_family: "JetBrains Mono",
    font_size: 14,
    theme: "zibuu-night",
    cursor_style: "block",
    cursor_blink: true,
    scrollback: 10000,
    copy_on_select: false,
    confirm_multiline_paste: true,
    auto_reconnect: false,
    local_shell: null,
  },
};
const groups: Group[] = [
  {
    id: "production",
    parent_id: null,
    name: "Producción",
    color: null,
    sort: 0,
    default_port: 22,
    default_username: "operador",
    default_identity_id: "prod",
  },
  {
    id: "web",
    parent_id: "production",
    name: "Web",
    color: null,
    sort: 1,
    default_port: null,
    default_username: null,
    default_identity_id: null,
  },
  {
    id: "data",
    parent_id: "production",
    name: "Datos",
    color: null,
    sort: 2,
    default_port: null,
    default_username: null,
    default_identity_id: null,
  },
  {
    id: "test",
    parent_id: null,
    name: "Pruebas",
    color: null,
    sort: 3,
    default_port: 22,
    default_username: "operador",
    default_identity_id: null,
  },
];
const key = (
  id: string,
  name: string,
  algorithm: string,
  bits: number | null,
  used_by: string[],
): SshKey => ({
  id,
  name,
  algorithm,
  bits,
  comment: "operador@example.com",
  fingerprint_sha256: `SHA256:DEMO-${id}-solo-datos-ficticios`,
  public_key: `ssh-ed25519 DEMO-NO-ES-UNA-LLAVE-VALIDA ${name}`,
  has_passphrase: false,
  created_at: 1797883200,
  used_by,
});
const keys: SshKey[] = [
  key("prod", "Producción", "Ed25519", null, ["web-01", "web-02"]),
  key("backups", "Respaldos", "RSA", 4096, ["db-02"]),
  key("test", "Pruebas", "ECDSA", 256, ["pruebas-01"]),
];
const identities: Identity[] = [
  {
    id: "prod",
    name: "Producción",
    username: "operador",
    auth_method: "key",
    key_id: "prod",
    has_password: false,
  },
];
const host = (
  id: string,
  address: string,
  group_id: string,
  os_hint: string,
  tags: string[],
  favorite = false,
): Host => ({
  id,
  group_id,
  name: id,
  address,
  port: 22,
  username: "operador",
  auth_method: "ask",
  identity_id: null,
  key_id: null,
  has_password: false,
  jump_host_id: null,
  agent_forwarding: false,
  keepalive_secs: 30,
  env: {},
  startup_command: null,
  terminal_profile_id: null,
  color: null,
  notes: "",
  favorite,
  os_hint,
  tags,
  created_at: 1797883200,
  updated_at: 1797883200,
});
const hosts: Host[] = [
  host("web-01", "web-01.example.com", "web", "Ubuntu", ["web"], true),
  host("web-02", "10.0.1.11", "web", "Debian", ["web"]),
  host("db-02", "192.0.2.20", "data", "Rocky Linux", ["datos"], true),
  host("api-01", "api-01.example.com", "production", "Ubuntu", ["api"]),
  host("cache-01", "10.0.2.10", "data", "Debian", ["cache"]),
  host("pruebas-01", "192.0.2.30", "test", "Fedora", ["pruebas"]),
];
const forwards: PortForward[] = [
  {
    id: "postgres",
    host_id: "db-02",
    kind: "local",
    bind_address: "127.0.0.1",
    bind_port: 5433,
    target_host: "127.0.0.1",
    target_port: 5432,
    auto_start: true,
  },
];
const known: KnownHost[] = [
  {
    id: "known-web",
    host_pattern: "web-02.example.com",
    key_type: "ssh-ed25519",
    fingerprint_sha256: "SHA256:DEMO-known-web",
    public_key: "DEMO",
    first_seen: 1797883200,
    last_seen: 1797883200,
  },
];
const tunnels: TunnelStatus[] = [];
const sessions = new Map<
    string,
    { channel: Channel<ArrayBuffer>; hostId: string | null; line: string }
  >(),
  pending = new Map<string, (answer: PromptAnswer) => void>(),
  trusted = new Set<string>();
function fail(code: string, detail = ""): never {
  throw { code, detail };
}
function report(names: string[]): ImportReport {
  return {
    created: names,
    updated: [],
    skipped: [],
    conflicts: [],
    warnings: [],
    needs_secret: names,
  };
}
function remove<T extends { id: string }>(items: T[], id: string) {
  const i = items.findIndex((x) => x.id === id);
  if (i < 0) fail("not_found");
  items.splice(i, 1);
}
function get<T extends { id: string }>(items: T[], id: string): T {
  const item = items.find((x) => x.id === id);
  if (!item) fail("not_found");
  return item!;
}
function send(id: string, text: string) {
  const session = sessions.get(id);
  if (session) session.channel.onmessage(new TextEncoder().encode(text).buffer);
}
async function prompt(event: string, data: object) {
  const request_id = uiId();
  const answer = new Promise<PromptAnswer>((resolve) =>
    pending.set(request_id, resolve),
  );
  await emit(event, { request_id, ...data });
  return answer;
}
/** Stands in for the system clipboard; selection fallback over plain HTTP. */
async function copyInBrowser(text:string){
 if(navigator.clipboard){await navigator.clipboard.writeText(text);return}
 const previous=document.activeElement as HTMLElement|null
 const input=document.createElement('textarea');input.value=text;input.style.position='fixed';input.style.opacity='0';input.setAttribute('aria-hidden','true');document.body.append(input);input.select()
 try{if(!document.execCommand('copy'))throw new Error('Clipboard unavailable')}finally{input.remove();previous?.focus()}
}

export async function installMock() {
  settings.disabled_modules = [];
  settings.language = "es";
  Object.assign(settings, JSON.parse(sessionStorage.getItem('kiitos-mock-settings') || '{}'));
  const params = new URL(window.location.href).searchParams;
  if (!sessionStorage.getItem("kiitos-mock-settings") && params.has("language")) settings.language = params.get("language")!;
  const scenario = params.get("scenario");
  const empty = scenario === "empty";
  const workspacesMock = createWorkspacesMock(params.has('sessionRestore'));
  const deletedHosts: string[] = JSON.parse(sessionStorage.getItem('kiitos-mock-deleted-hosts') || '[]');
  for (const id of deletedHosts) { const index = hosts.findIndex(h => h.id === id); if (index >= 0) hosts.splice(index, 1); }
  if (empty) for (const rows of [hosts, groups, keys, identities, forwards, known, tunnels]) rows.length = 0;
  const vault = {
    exists:
      scenario === "locked" ||
      sessionStorage.getItem("kiitos-mock-created") === "1",
    unlocked: false,
    keyring_available: !new URL(window.location.href).searchParams.has('noKeyring'),
    remember_on_device: false,
  };
  settings.onboarding_done = vault.exists;
  if (
    empty || scenario === "workspace" ||
    scenario === "changed" ||
    scenario === "credential" || scenario === "early-exit"
  ) {
    vault.exists = true;
    vault.unlocked = true;
    settings.onboarding_done = true;
  }
  let masterPassword = sessionStorage.getItem("kiitos-mock-master") || "Ficticia-Kiitos-2026";
  const backup = createBackupMock({
    exists: () => vault.exists, unlocked: () => vault.unlocked, masterPassword: () => masterPassword,
    addHost: () => {
      if (hosts.some(h => h.id === "restored-host")) return false;
      hosts.push({ ...host("restored-host", "restored.example.com", "test", "Debian", []), name: "web-01" });
      return true;
    },
    replace: password => {
      masterPassword = password;
      sessionStorage.setItem("kiitos-mock-master", password);
      sessionStorage.setItem("kiitos-mock-created", "1");
      // Simulate the desktop restart, retaining the blocking UI until navigation.
      setTimeout(() => { window.location.href = "/?scenario=locked"; }, 1200);
    },
  });
  const pickedTokens=new Set<string>();
  let touched = Date.now();
  setInterval(() => {
    if (
      vault.unlocked &&
      settings.autolock_minutes &&
      Date.now() - touched > settings.autolock_minutes * 60000
    ) {
      vault.unlocked = false;
      editorMock.reset();
      dockerMock.reset();
      vncMock.reset();
      void emit("vault://locked");
    }
  }, 1000);
  async function authorize(hostId: string) {
    const h = get(hosts, hostId);
    if (!trusted.has(hostId)) {
      const answer = await prompt("ssh://host-key", {
        info: {
          host: h.address,
          port: h.port || 22,
          key_type: "ssh-ed25519",
          fingerprint_sha256: "SHA256:DEMO-nueva-huella-del-servidor",
          public_key: "DEMO",
        },
        status:
          scenario === "changed"
            ? {
                status: "changed",
                previous_fingerprint: "SHA256:DEMO-huella-anterior",
              }
            : { status: "unknown" },
      });
      if (answer.kind !== "host_key" || answer.decision === "reject")
        fail("ssh_host_key_rejected");
      if (answer.decision === "always") trusted.add(hostId);
    }
    if (h.auth_method === "ask" || scenario === "credential") {
      const answer = await prompt("ssh://credential", {
        what: "password",
        host_id: h.id,
        host: h.address,
        username: h.username || "operador",
      });
      if (answer.kind !== "secret" || !answer.value) fail("cancelled");
    }
  }
  const editorMock = createEditorMock(hosts);
  const dockerMock = createDockerMock(editorMock.checkSudo, editorMock.addAudit);
  const minecraftMock = createMinecraftMock(editorMock.addAudit, empty);
  const vncMock = createVncMock(empty);
  const statsMock = createStatsMock();
  const systemMock = createSystemMock(editorMock.checkSudo, editorMock.addAudit);
  const operations=createOperationsMock({empty,hosts,groups,unlocked:()=>vault.unlocked,enabled:module=>!settings.disabled_modules.includes(module),prompt});
  const calls: { command: string; args: Record<string, unknown> }[] = [];
  Object.assign(window, { __kiitosMockCalls: calls });
  mockIPC(
    async (cmd, payload) => {
      const a = (payload as Record<string, unknown>) || {},
        arg = <T>(name: string) => a[name] as T,
        id = arg<string>("id");
      calls.push({ command: cmd, args: clone(a) });
      if (
        !vault.unlocked &&
        ![
          "vault_status",
          "vault_create",
          "vault_unlock",
          "app_info",
          "app_set_unsaved",
          "app_quit",
          "log_stream_stop_all",
          "vnc_close", "vnc_close_all",
          "settings_get", "settings_save", "system_locale",
          "prompt_answer",
          "backup_pick", "backup_unlock", "backup_restore", "backup_cancel",
        ].includes(cmd)
      )
        fail("locked");
      if (workspacesMock.handles(cmd)) return workspacesMock.call(cmd, a);
      if (backup.handles(cmd)) return backup.call(cmd, a);
      if(cmd === "key_forget_file"){pickedTokens.delete(arg<string>("token"));return}
      if(vncMock.handles(cmd)) return vncMock.call(cmd,a);
      if(minecraftMock.handles(cmd)) return minecraftMock.call(cmd,a);
      statsMock.observe(cmd, a);
      if (cmd === "system_stats") return statsMock.read(a);
      if(systemMock.handles(cmd)) return systemMock.call(cmd,a);
      if(dockerMock.handles(cmd,a)) return dockerMock.call(cmd,a);
      if(editorMock.handles(cmd)) return editorMock.call(cmd,a);
      if(cmd === "sftp_list" && new URL(window.location.href).searchParams.has("editorFixtures")) {
        const entries = await operations.call(cmd, a) as import("../api").Entry[];
        return [...entries, ...editorMock.entries(arg<string>("endpointId"), arg<string>("path"))];
      }
      if(operations.handles(cmd)) return operations.call(cmd,a);
      switch (cmd) {
      case "plugin:opener|open_url":return;
        case "vault_status":
          return { ...vault };
        case "vault_create":
        case "vault_unlock":
          if ((arg<string>("password") || "").length < 8)
            fail(cmd === "vault_create" ? "weak_password" : "wrong_password");
          if (cmd === "vault_unlock" && arg<string>("password") !== masterPassword) fail("wrong_password");
          if (cmd === "vault_create") { masterPassword = arg<string>("password"); sessionStorage.setItem("kiitos-mock-master", masterPassword); }
          vault.exists = true;
          vault.unlocked = true;
          vault.remember_on_device = arg<boolean>("remember");
          touched = Date.now();
          sessionStorage.setItem("kiitos-mock-created", "1");
          await emit("vault://unlocked");
          return { ...vault };
        case "vault_lock":
          editorMock.reset();
          dockerMock.reset();
          vncMock.reset();
          vault.unlocked = false;
          for (const resolve of pending.values())
            resolve({ kind: "secret", value: null, remember: false });
          pending.clear();
          pickedTokens.clear();
          await emit("vault://locked");
          return;
        case "vault_touch":
          touched = Date.now();
          return;
        case "vault_change_password":
          if (arg<string>("new").length < 8) fail("weak_password");
          return;
        case "log_stream_stop_all":
        case "app_set_unsaved":
        case "app_quit":
          return;
        case "app_info":
          return {
            version: "26W52A-MAIN-0.1.0",
            semver: "0.1.0",
            os: ["windows", "unc"].includes(new URL(window.location.href).searchParams.get("localPaths") || "") ? "windows" : "linux",
            arch: "x86_64",
            data_dir: "/home/operador/.local/share/kiitos",
            log_dir: "/home/operador/.local/share/kiitos/logs",
          };
        case "app_log":
          (window as unknown as { __kiitosLog?: string[] }).__kiitosLog = [...((window as unknown as { __kiitosLog?: string[] }).__kiitosLog || []), arg<string>("message")];
          return;
        case "clipboard_write":
          return copyInBrowser(arg<string>("text"));
        case "app_diagnostics_save":
          return "/home/operador/kiitos-log-2026-12-28.txt";
        case "app_diagnostics":
          return "Kiitos 0.1.0 · Linux x86_64 · Mock IPC · Sin secretos";
        case "system_locale":
          if (params.has("localeFailure")) throw new Error("Mock system locale failure");
          return params.get("systemLocale") || "es-MX";
        case "settings_get":
          return clone(settings);
        case "settings_save":
          Object.assign(settings, arg<AppSettings>("value"));
          sessionStorage.setItem('kiitos-mock-settings', JSON.stringify(settings));
          return clone(settings);
        case "prompt_answer":
          pending.get(arg<string>("requestId"))?.(arg<PromptAnswer>("answer"));
          pending.delete(arg<string>("requestId"));
          return;
        case "hosts_list":
          return clone(hosts);
        case "host_get":
          return clone(get(hosts, id));
        case "host_save": {
          const input = arg<HostInput>("input"),
            previous = id ? get(hosts, id) : undefined;
          const value: Host = {
            ...input,
            id: id || uiId(),
            created_at: previous?.created_at || Date.now(),
            updated_at: Date.now(),
            has_password: input.clear_password
              ? false
              : !!input.password || !!previous?.has_password,
          };
          delete (value as Partial<HostInput>).password;
          delete (value as Partial<HostInput>).clear_password;
          if (id) Object.assign(previous!, value);
          else hosts.push(value);
          return clone(value);
        }
        case "host_delete":
          remove(hosts, id);
          deletedHosts.push(id); sessionStorage.setItem("kiitos-mock-deleted-hosts", JSON.stringify(deletedHosts));
          return;
        case "host_set_favorite":
          get(hosts, id).favorite = arg<boolean>("favorite");
          return;
        case "hosts_move":
          arg<string[]>("ids").forEach(
            (id) => (get(hosts, id).group_id = arg<string | null>("groupId")),
          );
          return;
        case "host_duplicate": {
          const h = clone(get(hosts, id));
          h.id = uiId();
          h.name += " (copia)";
          hosts.push(h);
          return h;
        }
        case "host_test_connection":
          await authorize(arg<string>("hostId"));
          return "Linux 6.8.0 · Conexión SSH correcta";
        case "host_exec":
          return { exit_code: 0, stdout: "Linux 6.8.0", stderr: "" };
        case "groups_list":
          return clone(groups);
        case "group_save": {
          const input = arg<GroupInput>("input"),
            value = {
              ...input,
              id: id || uiId(),
              sort: input.sort || 0,
            };
          if (id) Object.assign(get(groups, id), value);
          else groups.push(value);
          return value;
        }
        case "group_delete": {
          const g = get(groups, id);
          hosts
            .filter((h) => h.group_id === id)
            .forEach((h) => {
              if (arg<string>("mode") === "delete_hosts") remove(hosts, h.id);
              else h.group_id = g.parent_id;
            });
          groups
            .filter((x) => x.parent_id === id)
            .forEach((x) => (x.parent_id = g.parent_id));
          remove(groups, id);
          return;
        }
        case "tags_list":
          return [...new Set(hosts.flatMap((h) => h.tags))];
        case "identities_list":
          return clone(identities);
        case "identity_save": {
          const input = arg<IdentityInput>("input"),
            value: Identity = {
              id: id || uiId(),
              name: input.name,
              username: input.username,
              auth_method: input.auth_method || "ask",
              key_id: input.key_id,
              has_password: input.clear_password
                ? false
                : !!input.password ||
                  (id ? get(identities, id).has_password : false),
            };
          if (id) Object.assign(get(identities, id), value);
          else identities.push(value);
          return value;
        }
        case "identity_delete":
          remove(identities, id);
          return;
        case "forwards_list":
          return clone(
            forwards.filter((f) => !a.hostId || f.host_id === a.hostId),
          );
        case "forward_save": {
          const input = arg<PortForwardInput>("input"),
            value = {
              ...input,
              id: id || uiId(),
              bind_address: input.bind_address || "127.0.0.1",
            };
          if (id) Object.assign(get(forwards, id), value);
          else forwards.push(value);
          return value;
        }
        case "forward_delete":
          remove(forwards, id);
          return;
        case "tunnel_start": {
          const forward_id = arg<string>("forwardId");
          if (!tunnels.some((t) => t.forward_id === forward_id))
            tunnels.push({
              forward_id,
              started_at: Date.now(),
              connections: 1,
              bytes_in: 2048,
              bytes_out: 1024,
            });
          return;
        }
        case "tunnel_stop": {
          const i = tunnels.findIndex((t) => t.forward_id === a.forwardId);
          if (i >= 0) tunnels.splice(i, 1);
          return;
        }
        case "tunnels_autostart": {
          const ids = forwards
            .filter((f) => f.host_id === a.hostId && f.auto_start)
            .map((f) => f.id);
          ids.forEach((forward_id) => {
            if (!tunnels.some((t) => t.forward_id === forward_id))
              tunnels.push({
                forward_id,
                started_at: Date.now(),
                connections: 0,
                bytes_in: 0,
                bytes_out: 0,
              });
          });
          return ids;
        }
        case "tunnels_status":
          return clone(tunnels);
        case "known_hosts_list":
          return clone(known);
        case "known_host_delete":
          remove(known, id);
          return;
        case "terminal_open_docker":
        case "terminal_open_ssh":
        case "terminal_open_local": {
          const hostId =
            cmd !== "terminal_open_local" ? arg<string>("hostId") : null;
          if (cmd === "terminal_open_docker") {
            if (hostId === "web-02" && arg<boolean>("sudo")) fail("docker_shell_needs_access");
            dockerMock.check(hostId!, arg<boolean>("sudo"));
          } else if (hostId) await authorize(hostId);
          const session_id = uiId(),
            title = cmd === "terminal_open_docker" ? `Docker · ${arg<string>("container")}` : hostId ? get(hosts, hostId).name : "Terminal local";
          sessions.set(session_id, {
            hostId,
            channel: arg<Channel<ArrayBuffer>>("onOutput"),
            line: "",
          });
          setTimeout(
            () =>
              send(
                session_id,
                `\x1b[36mKiitos · ${title}\x1b[0m\r\nSesión de demostración. Escribe un comando.\r\n\r\n\x1b[32moperador@${title}:~$\x1b[0m `,
              ),
            0,
          );
          if(scenario === "early-exit"){sessions.delete(session_id);await emit("terminal://exit",{session_id,code:0})}
          return { session_id, title };
        }
        case "terminal_write":
        case "terminal_broadcast": {
          const ids =
            cmd === "terminal_write"
              ? [arg<string>("sessionId")]
              : arg<string[]>("sessionIds");
          for (const sid of ids) {
            const s = sessions.get(sid);
            if (!s) continue;
            const text = arg<string>("data");
            for (const c of text) {
              if (c === "\r") {
                const line = s.line.trim();
                s.line = "";
                if (line === "exit") {
                  send(sid, "\r\nlogout\r\n");
                  await emit("terminal://exit", { session_id: sid, code: 0 });
                  sessions.delete(sid);
                } else
                  send(
                    sid,
                    `\r\n${line === "pwd" ? "/home/operador" : line === "uname -sr" ? "Linux 6.8.0" : line.startsWith("echo ") ? line.slice(5) : line ? `Salida simulada: ${line}` : ""}\r\n\x1b[32moperador@${s.hostId || "local"}:~$\x1b[0m `,
                  );
              } else if (c === "\u007f") {
                s.line = s.line.slice(0, -1);
                send(sid, "\b \b");
              } else {
                s.line += c;
                send(sid, c);
              }
            }
          }
          return;
        }
        case "terminal_resize":
          return;
        case "terminal_close":
          sessions.delete(arg<string>("sessionId"));
          return;
        case "terminal_sessions":
          return [...sessions.values()].flatMap((s) =>
            s.hostId ? [s.hostId] : [],
          );
        case "keys_list":
          return clone(keys);
        case "key_generate": {
          const alg = arg<string>("algorithm"),
            k = key(
              uiId(),
              arg<string>("name"),
              alg === "ed25519"
                ? "Ed25519"
                : alg.startsWith("rsa")
                  ? "RSA"
                  : "ECDSA",
              alg.includes("4096")
                ? 4096
                : alg.includes("3072")
                  ? 3072
                  : alg.includes("384")
                    ? 384
                    : alg.includes("256")
                      ? 256
                      : null,
              [],
            );
          k.comment = arg<string>("comment");
          keys.push(k);
          return k;
        }
        case "key_inspect":
          if(a.fileToken && !pickedTokens.has(arg<string>("fileToken")))fail("not_found");
          return {
            needs_passphrase:
              arg<string>("text").includes("ENCRYPTED") && !a.passphrase,
            info: {
              ...key("import", "Importada", "Ed25519", null, []),
              encrypted: arg<string>("text").includes("ENCRYPTED"),
            },
          };
        case "key_import": {
          if(a.fileToken && !pickedTokens.delete(arg<string>("fileToken")))fail("not_found");
          const k = key(
            uiId(),
            arg<string>("name"),
            "Ed25519",
            null,
            [],
          );
          k.has_passphrase = arg<boolean>("keepPassphrase");
          keys.push(k);
          return k;
        }
        case "key_pick_file": {
          const token=uiId();pickedTokens.add(token);
          return {name:"id_ed25519",token};
        }
        case "key_rename":
          get(keys, id).name = arg<string>("name");
          return clone(get(keys, id));
        case "key_delete":
          remove(keys, id);
          return;
        case "key_export_private":
          if (arg<string>("masterPassword").length < 8) fail("wrong_password");
          return "/home/operador/llave-exportada";
        case "key_export_public":
          return "/home/operador/llave.pub";
        case "key_deploy":
          return;
        case "agent_keys":
          return [
            {
              algorithm: "Ed25519",
              fingerprint_sha256: "SHA256:DEMO-agente-desarrollo",
              comment: "Agente · desarrollo",
              public_key: "ssh-ed25519 DEMO agente",
            },
          ];
        case "export_to_file": {
          const chosen = arg<string[]>('sections');
          const data: Record<string, unknown> = {};
          for (const section of chosen) {
            if (section === 'desktops') {
              data.desktops = await vncMock.call('vnc_list', {});
              data.mosaics = await vncMock.call('vnc_mosaic_list', {});
            } else if (section === 'minecraft_servers') data[section] = await minecraftMock.call('mc_list', {});
            else if (section === 'monitors') data[section] = (await operations.call('monitors_list', {}) as import('../bindings').MonitorSummary[]).map(item => item.monitor);
            else if (section === 'automations' || section === 'snippets') data[section] = await operations.call(section + '_list', {});
            else if (section === 'zabbix_servers') data[section] = await operations.call('zabbix_servers_list', {});
            else data[section] = clone(({ groups, hosts, identities, port_forwards: forwards } as Record<string, unknown>)[section] || []);
          }
          Object.assign(window, { __kiitosMockExport: { format: 'kiitos-export', schema: 1, sections: data } });
          return "/home/operador/kiitos.json";
        }
        case "import_pick_file":
          return arg<string>("kind") === "csv"
            ? {
                name: "hosts.csv",
                text: "name,address,port,username,group,tags\nweb-importado,192.0.2.42,22,operador,Pruebas,web",
              }
            : {
                name: "kiitos.json",
                text: JSON.stringify({
                  format: "kiitos-export",
                  schema: 1,
                  sections: {
                    hosts: [{ name: "web-importado", address: "192.0.2.42" }],
                  },
                }),
              };
        case "import_kiitos": {
          try {
            JSON.parse(arg<string>("text"));
          } catch {
            fail("json");
          }
          if (
            !arg<boolean>("dryRun") &&
            !hosts.some((h) => h.id === "web-importado")
          )
            hosts.push(
              host("web-importado", "192.0.2.42", "test", "Linux", [
                "importado",
              ]),
            );
          return {
            ...report(["web-importado"]),
            warnings: ["Las credenciales deben añadirse después de importar."],
          };
        }
        case "import_ssh_config_read":
          return {
            hosts: [
              {
                alias: "bastion",
                host_name: "bastion.example.com",
                port: 22,
                user: "operador",
                proxy_jump: null,
                identity_files: ["~/.ssh/id_ed25519"],
                forward_agent: false,
                local_forwards: [],
                remote_forwards: [],
                dynamic_forwards: [],
              },
            ],
            ignored_patterns: ["*", "*.interno"],
          };
        case "import_ssh_config_apply": {
          const list = arg<SshConfigHost[]>("hosts");
          list.forEach((h) =>
            hosts.push(
              host(
                h.alias,
                h.host_name || h.alias,
                arg<string>("groupId") || "test",
                "Linux",
                [],
              ),
            ),
          );
          return report(list.map((h) => h.alias));
        }
        case "csv_template":
          return "name,address,port,username,group,tags\n";
        case "csv_template_save":
          return "/home/operador/plantilla.csv";
        case "import_csv_parse":
          return {
            hosts: [
              {
                name: "web-importado",
                address: "192.0.2.42",
                port: 22,
                username: "operador",
                group_path: ["Pruebas"],
                tags: ["web"],
              },
            ],
            errors: [],
          };
        case "import_csv_apply": {
          const list = arg<CsvHost[]>("hosts");
          list.forEach((h) =>
            hosts.push(host(h.name, h.address, "test", "Linux", h.tags)),
          );
          return report(list.map((h) => h.name));
        }
        case "import_known_hosts":
          return { added: 2, existing: 1, hashed: 1, invalid: 0 };
        default:
          throw new Error(`Unhandled mock command: ${cmd}`);
      }
    },
    { shouldMockEvents: true },
  );
}
