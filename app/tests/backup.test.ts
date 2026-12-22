import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { createPinia, setActivePinia } from "pinia";
import { clearMocks } from "@tauri-apps/api/mocks";
import { installMock } from "../src/mock/backend";
import { backup, hosts } from "../src/api";
import { useBackup } from "../src/stores/backup";
import { useWorkspace } from "../src/stores/workspace";
import { useOperations } from "../src/stores/operations";
import { es } from "../src/locales/es";
// Fictitious fixture, split so secret scanners do not mistake it for a real one.
const password = ["Ficticia", "Respaldo", "2026"].join("-");
beforeEach(async () => {
  vi.useFakeTimers(); sessionStorage.clear();
  window.history.replaceState({}, "", "/?scenario=workspace");
  vi.stubGlobal("matchMedia", vi.fn(() => ({ matches: false, addEventListener: vi.fn(), removeEventListener: vi.fn() })));
  setActivePinia(createPinia()); await installMock(); await useWorkspace().initialize();
});
afterEach(() => { vi.restoreAllMocks(); vi.clearAllTimers(); vi.useRealTimers(); clearMocks(); vi.unstubAllGlobals(); });
async function preview() { const b = useBackup(); await b.pick(); b.password = password; await b.unlock(); return b; }
describe("backup workflow", () => {
  it("requires 12 characters and matching confirmation before saving, then clears passwords and shows the path", async () => {
    const b = useBackup(), create = vi.spyOn(backup, "create"); b.create();
    b.password = b.repeat = "short"; await b.save(); expect(create).not.toHaveBeenCalled(); expect(b.validation).toBe(es.backup.minimum);
    b.password = password; b.repeat = "different-long-password"; await b.save(); expect(create).not.toHaveBeenCalled(); expect(b.validation).toBe(es.vault.mismatch);
    b.repeat = password; expect(b.strength).toBe(3); await b.save();
    expect(create).toHaveBeenCalledWith(password); expect(b.phase).toBe("closed"); expect(b.password).toBe(""); expect(b.repeat).toBe("");
    expect(useWorkspace().notices.at(-1)?.text).toContain("/home/operador/Respaldos/kiitos-ficticio.kiitosbak");
  });
  it("keeps password errors actionable and supports retry without retaining the failed password", async () => {
    const b = useBackup(); await b.pick(); b.password = "incorrecta"; await b.unlock();
    expect(b.phase).toBe("password"); expect(b.validation).toBe(es.errors.wrong_password); expect(b.password).toBe("");
    b.password = password; await b.unlock(); expect(b.preview?.duplicate_hosts).toEqual(["web-01"]);
    expect(b.preview?.info.created_at).toBe(1797930000000);
  });
  it("calls cancel, clears decrypted preview and makes the mock reject a later restore", async () => {
    const b = await preview(), cancel = vi.spyOn(backup, "cancel"); await b.cancel();
    expect(cancel).toHaveBeenCalledOnce(); expect(b.phase).toBe("closed"); expect(b.preview).toBeUndefined();
    await expect(backup.restore("merge", null)).rejects.toMatchObject({ code: "not_found" });
  });
  it("clears the picked session when the file chooser is cancelled", async () => {
    vi.spyOn(backup, "pick").mockResolvedValue(null); const cancel = vi.spyOn(backup, "cancel");
    await useBackup().pick(); expect(cancel).toHaveBeenCalledOnce(); expect(useBackup().phase).toBe("closed");
  });
  it("shows merge results and reloads workspace and monitors without a master password", async () => {
    const b = await preview(), s = useWorkspace(), o = useOperations();
    const refresh = vi.spyOn(s, "refresh"), monitors = vi.spyOn(o, "refresh"), restore = vi.spyOn(backup, "restore");
    const count = (await hosts.list()).length; await b.restore();
    expect(restore).toHaveBeenCalledWith("merge", null); expect(b.phase).toBe("report"); expect(b.report?.dropped).toBe(1);
    expect(refresh).toHaveBeenCalledOnce(); expect(monitors).toHaveBeenCalledOnce(); expect(s.hosts.length).toBe(count + 1);
  });
  it("requires the current master password for replacement and keeps the restart blocking", async () => {
    const b = await preview(); b.mode = "replace"; b.choose(); b.master = "incorrecta"; await b.restore();
    expect(b.phase).toBe("confirm"); expect(b.validation).toBe(es.errors.wrong_password); expect(b.master).toBe("");
    b.master = "Ficticia-Kiitos-2026"; await b.restore(); expect(b.phase).toBe("restarting");
    await b.cancel(); expect(b.phase).toBe("restarting"); expect(b.master).toBe("");
  });
  it("offers only replace on a fresh vault and validates a new master password twice", async () => {
    useWorkspace().vault = { exists: false, unlocked: false, keyring_available: false, remember_on_device: false };
    const b = await preview(), restore = vi.spyOn(backup, "restore"); expect(b.fresh).toBe(true); expect(b.mode).toBe("replace"); b.choose();
    b.master = "short"; await b.restore(); expect(restore).not.toHaveBeenCalled();
    b.master = "Ficticia-Nueva-2026"; b.masterRepeat = "different"; await b.restore(); expect(restore).not.toHaveBeenCalled();
    b.masterRepeat = b.master; restore.mockResolvedValue({ restart: true, merge: null }); await b.restore(); expect(b.phase).toBe("restarting"); expect(b.masterRepeat).toBe("");
  });
  it("does not open a decrypted preview if the vault locks while unlock is pending", async () => {
    const b = useBackup(); await b.pick();
    let resolve!: (value: Awaited<ReturnType<typeof backup.unlock>>) => void;
    vi.spyOn(backup, "unlock").mockReturnValue(new Promise(done => { resolve = done; }));
    const cancel = vi.spyOn(backup, "cancel"); b.password = password; const unlocking = b.unlock(); useWorkspace().vault.unlocked = false; b.onLocked();
    resolve({ info: { created_at: 0, app_version: "1" }, tables: [], duplicate_hosts: [] }); await unlocking;
    expect(cancel).toHaveBeenCalledOnce(); expect(b.phase).toBe("closed"); expect(b.preview).toBeUndefined();
  });
  it("translates invalid/newer backup errors without closing the password form", async () => {
    for (const code of ["backup_invalid", "backup_newer"] as const) {
      const b = useBackup(); if (b.phase !== "closed") await b.cancel(); await b.pick();
      vi.spyOn(backup, "unlock").mockRejectedValueOnce({ code, detail: "" }); b.password = password; await b.unlock();
      expect(b.validation).toBe(es.errors[code]); expect(b.phase).toBe("password");
    }
  });
});
