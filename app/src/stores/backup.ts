import { computed, ref } from "vue";
import { defineStore } from "pinia";
import { app, backup, isBackendError } from "../api";
import type { MergeReport, RestoreMode, RestorePreview } from "../api";
import { i18n } from "../i18n";
import { useWorkspace } from "./workspace";
import { useOperations } from "./operations";

export const useBackup = defineStore("backup", () => {
  const s = useWorkspace(), o = useOperations(), t = i18n.global.t;
  const phase = ref<"closed" | "create" | "password" | "preview" | "confirm" | "report" | "restarting">("closed");
  const busy = ref(false), file = ref(""), password = ref(""), repeat = ref("");
  const master = ref(""), masterRepeat = ref(""), validation = ref("");
  const fresh = ref(false), mode = ref<RestoreMode>("replace");
  const preview = ref<RestorePreview>(), report = ref<MergeReport>();
  let invalidated = false;
  const strength = computed(() => !password.value ? 0 : password.value.length < 12 ? 1 : password.value.length >= 16 && /[A-Z]/.test(password.value) && /[^a-zA-Z]/.test(password.value) ? 3 : 2);
  function clearPasswords() {
    password.value = repeat.value = master.value = masterRepeat.value = "";
  }
  function reset() {
    clearPasswords();
    validation.value = file.value = "";
    preview.value = undefined;
    report.value = undefined;
  }
  async function finish() {
    clearPasswords();
    if (invalidated) {
      try { await backup.cancel(); } catch (e) { s.error(e); }
      reset();
      phase.value = "closed";
      invalidated = false;
    }
    busy.value = false;
  }
  function onLocked() {
    if (phase.value === "restarting") return;
    if (busy.value) {
      invalidated = true;
      reset();
      phase.value = "closed";
    } else void cancel();
  }
  function failure(error: unknown, creating = false) {
    const code = isBackendError(error) ? error.code : "unknown";
    validation.value = code === "weak_password" ? t(creating ? "backup.minimum" : "vault.minimum") : i18n.global.te(`errors.${code}`) ? t(`errors.${code}`) : t("app.error");
  }
  function create() {
    if (busy.value || phase.value !== "closed") return;
    reset();
    phase.value = "create";
  }
  async function pick() {
    if (busy.value || phase.value !== "closed") return;
    reset();
    fresh.value = !s.vault.exists;
    mode.value = fresh.value ? "replace" : "merge";
    busy.value = true;
    try {
      const name = await backup.pick();
      if (invalidated || (!fresh.value && !s.vault.unlocked)) await backup.cancel();
      else if (name) { file.value = name; phase.value = "password"; }
      else await backup.cancel();
    } catch (e) {
      s.error(e);
      await backup.cancel().catch(e => s.error(e));
    } finally { await finish(); }
  }
  async function cancel() {
    if (busy.value || phase.value === "restarting" || phase.value === "closed") return;
    busy.value = true;
    clearPasswords();
    try {
      await backup.cancel();
      reset();
      phase.value = "closed";
    } catch (e) { if (!invalidated) failure(e); }
    finally { busy.value = false; }
  }
  async function save() {
    if (busy.value) return;
    validation.value = "";
    if (password.value.length < 12) { validation.value = t("backup.minimum"); return; }
    if (password.value !== repeat.value) { validation.value = t("vault.mismatch"); return; }
    busy.value = true;
    try {
      const path = await backup.create(password.value);
      if (invalidated) return;
      if (path) s.notify(t("backup.created", { path }));
      reset();
      phase.value = "closed";
    } catch (e) { failure(e, true); }
    finally { await finish(); }
  }
  async function unlock() {
    if (busy.value) return;
    validation.value = "";
    busy.value = true;
    try {
      const result = await backup.unlock(password.value);
      if (invalidated) return;
      preview.value = result;
      if (!fresh.value && !s.vault.unlocked) { await backup.cancel(); reset(); phase.value = "closed"; }
      else phase.value = "preview";
    } catch (e) { if (!invalidated) failure(e); }
    finally { await finish(); }
  }
  function choose() {
    validation.value = "";
    if (mode.value === "replace") phase.value = "confirm";
    else void restore();
  }
  function back() {
    clearPasswords();
    validation.value = "";
    phase.value = "preview";
  }
  async function restore() {
    if (busy.value) return;
    validation.value = "";
    const replacing = mode.value === "replace";
    if (replacing && fresh.value) {
      if (master.value.length < 8) { validation.value = t("vault.minimum"); return; }
      if (master.value !== masterRepeat.value) { validation.value = t("vault.mismatch"); return; }
    }
    busy.value = true;
    if (replacing) phase.value = "restarting";
    try {
      const outcome = await backup.restore(mode.value, replacing ? master.value : null);
      clearPasswords();
      if (invalidated) return;
      if (outcome.restart) { phase.value = "restarting"; return; }
      report.value = outcome.merge || undefined;
      phase.value = "report";
      await reload();
    } catch (e) {
      if (phase.value === "restarting") phase.value = "confirm";
      if (!invalidated) failure(e);
    } finally { await finish(); }
  }
  async function reload() {
    validation.value = "";
    try {
      await Promise.all([s.refresh(), o.refresh(), app.getSettings().then(value => { s.settings = value; })]);
    } catch { validation.value = t("backup.reloadFailed"); }
  }
  return { phase, busy, file, password, repeat, master, masterRepeat, validation, fresh, mode, preview, report, strength, create, pick, cancel, onLocked, save, unlock, choose, back, restore, reload };
});
