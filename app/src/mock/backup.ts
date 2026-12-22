import type { RestorePreview, TableCount } from "../bindings";

/** Fictitious browser-only responses; this mock never reads or writes a backup. */
export function createBackupMock(context: {
  exists: () => boolean;
  unlocked: () => boolean;
  addHost: () => boolean;
  replace: (password: string) => void;
  masterPassword: () => string;
}) {
  let picked = false, opened = false;
  const fail = (code: string): never => { throw { code, detail: "" }; };
  const rows = (): TableCount[] => [
    { table: "host", in_backup: 3, new: 1 },
    { table: "secret", in_backup: 4, new: 2 },
    { table: "ssh_key", in_backup: 2, new: 1 },
    { table: "identity", in_backup: 1, new: 0 },
    { table: "host_group", in_backup: 2, new: 0 },
    { table: "monitor", in_backup: 2, new: 1 },
  ];
  return {
    handles: (cmd: string) => cmd.startsWith("backup_"),
    call(cmd: string, args: Record<string, unknown>) {
      const password = String(args.password || "");
      switch (cmd) {
        case "backup_create":
          if (!context.unlocked()) fail("locked");
          if (password.length < 12) fail("weak_password");
          return "/home/operador/Respaldos/kiitos-ficticio.kiitosbak";
        case "backup_pick":
          picked = true;
          opened = false;
          return "kiitos-ficticio.kiitosbak";
        case "backup_unlock": {
          if (!picked) fail("not_found");
          if (password !== "Ficticia-Respaldo-2026") fail("wrong_password");
          opened = true;
          const preview: RestorePreview = {
            info: { created_at: 1797930000000, app_version: "1.1.0-beta.1" },
            tables: rows(), duplicate_hosts: context.exists() ? ["web-01"] : [],
          };
          return preview;
        }
        case "backup_restore": {
          if (!opened) fail("not_found");
          if (args.mode === "merge") {
            if (!context.unlocked()) fail("locked");
            const added = context.addHost();
            opened = picked = false;
            return { restart: false, merge: { added: rows().map(row => ({ ...row, new: added ? row.new : 0 })), dropped: 1 } };
          }
          if (args.mode !== "replace") fail("invalid");
          const master = String(args.masterPassword || "");
          if (context.exists() ? master !== context.masterPassword() : master.length < 8)
            fail(context.exists() ? "wrong_password" : "weak_password");
          opened = picked = false;
          context.replace(master);
          return { restart: true, merge: null };
        }
        case "backup_cancel":
          picked = opened = false;
          return;
        default: fail("invalid");
      }
    },
  };
}
