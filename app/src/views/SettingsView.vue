<script setup lang="ts">
import { storeToRefs } from "pinia";
import { useNavigation } from "../stores/navigation";
import { settingsSections, optionalModules, backgroundModules, moduleIcons } from "../utils/navigation";
const navigation = useNavigation();
const { settingsSection: section } = storeToRefs(navigation);
import ActionLog from "../components/ActionLog.vue";
import { useEditorSettings } from "../stores/editorSettings";
const editorSettings = useEditorSettings();
import { openUrl } from "@tauri-apps/plugin-opener";
import { copyText } from "../utils/ui";
import { computed, ref, reactive, onBeforeUnmount, watch } from "vue";
import { useI18n } from "vue-i18n";
import { languages } from "../i18n";
import { applyLanguage } from "../utils/language";
import {
  ShieldCheck,
  Copy,
  Download,
  ExternalLink,
  LockKeyhole,
} from "lucide-vue-next";
import { useWorkspace } from "../stores/workspace";
import { useBackup } from "../stores/backup";
import { useOperations } from "../stores/operations";
import { app, vault, type AppSettings } from "../api";
import { applyAppearance } from "../theme/tokens";
import UiButton from "../components/UiButton.vue";
import BrandLogo from "../components/BrandLogo.vue";
import Modal from "../components/Modal.vue";
import FieldGrid, { type Field } from "../components/FieldGrid.vue";
const o = useOperations();
const b = useBackup();
const updateBusy=ref(false);
async function checkUpdates(){updateBusy.value=true;await o.checkUpdate();updateBusy.value=false}
const s = useWorkspace(),
  { t } = useI18n(),
  draft = reactive<AppSettings>(JSON.parse(JSON.stringify(s.settings!))),
  busy = ref(false),
  change = ref(false),
  current = ref(""),
  next = ref(""),
  repeat = ref(""),
  validation = ref("");
draft.disabled_modules ||= [];
function toggleModule(kind: string, enabled: boolean) {
  if (!enabled && s.disableReason(kind)) return;
  draft.disabled_modules = enabled ? draft.disabled_modules.filter(item => item !== kind) : [...draft.disabled_modules, kind];
}
// Pinia exposes proxies; create an editable snapshot without serializing secrets.
const options = (items: string[], prefix = "settings") =>
  items.map((value) => ({ value, label: t(`${prefix}.${value}`) }));
const security = computed<Field[]>(() => [
  {
    key: "autolock_minutes",
    label: "settings.autoLock",
    kind: "select",
    options: [
      { value: "0", label: t("settings.never") },
      ...[1, 5, 15, 30, 60].map((n) => ({
        value: String(n),
        label: t("settings.minutes", { count: n }),
      })),
    ],
  },
  { key: "lock_on_suspend", label: "settings.lockSuspend", kind: "checkbox" },
  ...(s.vault.keyring_available
    ? [
        {
          key: "remember_on_device",
          label: "settings.remember",
          kind: "checkbox" as const,
        },
      ]
    : []),
]);
const appearance = computed<Field[]>(() => [
  { key: "language", label: "settings.language", kind: "select", options: [{ value: "system", label: t("settings.automaticLanguage") }, ...languages.map(language => ({ value: language.code, label: language.name }))] },
  {
    key: "theme",
    label: "settings.theme",
    kind: "select",
    options: options(["system", "light", "dark"]),
  },
  {
    key: "density",
    label: "settings.density",
    kind: "select",
    options: options(["compact", "comfortable"]),
  },
]);
const terminalFields = computed<Field[]>(() => [
  {
    key: "font_family",
    label: "settings.font",
    kind: "select",
    options: [
      { value: "JetBrains Mono", label: t("settings.jetbrains") },
      { value: "monospace", label: t("settings.monospace") },
    ],
  },
  {
    key: "font_size",
    label: "settings.fontSize",
    kind: "number",
    min: 8,
    max: 36,
  },
  {
    key: "theme",
    label: "settings.terminalTheme",
    kind: "select",
    options: [
      { value: "zibuu-night", label: t("settings.zibuuNight") },
      { value: "dracula", label: t("settings.dracula") },
      { value: "solarized", label: t("settings.solarizedDark") },
      { value: "light", label: t("settings.light") },
    ],
  },
  {
    key: "cursor_style",
    label: "settings.cursor",
    kind: "select",
    options: options(["block", "underline", "bar"]),
  },
  {
    key: "scrollback",
    label: "settings.scrollback",
    kind: "number",
    min: 100,
    max: 100000,
  },
  { key: "local_shell", label: "settings.localShell" },
  { key: "cursor_blink", label: "settings.blink", kind: "checkbox" },
  { key: "copy_on_select", label: "settings.copySelect", kind: "checkbox" },
  {
    key: "confirm_multiline_paste",
    label: "settings.pasteConfirm",
    kind: "checkbox",
  },
  { key: "auto_reconnect", label: "settings.autoReconnect", kind: "checkbox" },
]);
const general = computed<Field[]>(() => [
  { key: "close_to_tray", label: "settings.tray", kind: "checkbox" },
  { key: "start_with_system", label: "settings.startSystem", kind: "checkbox" },
  { key: "agent_path", label: "settings.agentPath" },
  {
    key: "update_channel",
    label: "settings.updateChannel",
    kind: "select",
    options: options(["stable", "beta"]),
  },
  { key: "check_updates", label: "settings.checkUpdates", kind: "checkbox" },
]);
watch(
  () => [draft.theme, draft.density],
  () => applyAppearance(draft.theme, draft.density),
);
watch(() => draft.language, value => { void applyLanguage(value); });
async function save() {
  busy.value = true;
  try {
    const value = JSON.parse(JSON.stringify(draft)) as AppSettings;
    value.autolock_minutes = Number(value.autolock_minutes);
    value.agent_path = value.agent_path || null;
    value.terminal.local_shell = value.terminal.local_shell || null;
    await s.saveSettings(value);
    s.notify(t("app.saved"));
  } catch (e) {
    s.error(e);
  } finally {
    busy.value = false;
  }
}
async function diagnostics() {
  await s.run(async () => {
    await copyText(await app.diagnostics());
    s.notify(t("app.copied"));
  });
}
async function saveDiagnostics() {
  await s.run(async () => {
    const path = await app.saveDiagnostics();
    if (path) s.notify(t("settings.diagnosticsSaved"), path);
  });
}
function close() {
  current.value = "";
  next.value = "";
  repeat.value = "";
  validation.value = "";
  change.value = false;
}
async function password() {
  validation.value = "";
  if (next.value.length < 8) {
    validation.value = "vault.minimum";
    return;
  }
  if (next.value !== repeat.value) {
    validation.value = "vault.mismatch";
    return;
  }
  busy.value = true;
  try {
    await vault.changePassword(current.value, next.value);
    s.notify(t("settings.passwordChanged"));
    close();
  } catch (e) {
    s.error(e);
  } finally {
    current.value = "";
    next.value = "";
    repeat.value = "";
    busy.value = false;
  }
}
onBeforeUnmount(() => {
  close();
  if (s.settings) { applyAppearance(s.settings.theme, s.settings.density); void applyLanguage(s.settings.language); }
});
</script>
<template>
  <section class="page-scroll settings-view">
    <header class="view-header">
      <div>
        <h1>{{ t("settings.title") }}</h1>
        <p>{{ t("settings.subtitle") }}</p>
      </div>
      <UiButton
        v-if="section !== 'about' && section !== 'backup' && section !== 'audit'"
        primary
        :label="t('settings.save')"
        type="submit"
        form="settings-form"
        :loading="busy"
      />
    </header>
    <nav v-if="navigation.collapsed" class="settings-nav" :aria-label="t('settings.title')">
      <label class="field">
        <span>{{ t('settings.section') }}</span>
        <span class="select-control"><select v-model="section">
          <option v-for="item in settingsSections" :key="item" :value="item">{{ t(`settings.${item}`) }}</option>
        </select></span>
      </label>
      <UiButton :label="t('portable.title')" @click="s.go('portable')"><Copy :size="16" />{{ t('portable.title') }}</UiButton>
    </nav>
    <div class="settings-layout">
      <ActionLog v-if="section === 'audit'" />
      <div v-else-if="section === 'backup'" class="settings-groups">
        <section class="card settings-card">
          <h2>{{ t('backup.title') }}</h2>
          <p class="muted">{{ t('backup.description') }}</p>
          <div class="backup-actions"><UiButton primary :label="t('backup.create')" :disabled="b.busy" @click="b.create" /><UiButton :label="t('backup.restore')" :loading="b.busy" @click="b.pick" /></div>
        </section>
        <section class="card settings-card">
          <h2>{{ t('settings.goodToKnow') }}</h2>
          <div class="callout warning"><ShieldCheck :size="20" /><span>{{ t('backup.warning') }}</span></div>
          <p class="muted">{{ t('backup.excluded') }}</p>
        </section>
      </div>
      <form v-else id="settings-form" class="settings-groups" :class="`settings-${section}`" @submit.prevent="save">
        <template v-if="section === 'security'">
          <section class="card settings-card"><h2>{{ t('settings.autoLockGroup') }}</h2><FieldGrid :fields="security" :model="draft as unknown as Record<string, unknown>" /></section>
          <section class="card settings-card">
            <h2>{{ t('settings.masterPassword') }}</h2>
            <p class="muted">{{ t('settings.changeWarning') }}</p>
            <UiButton :label="t('settings.changePassword')" @click="change = true"><LockKeyhole :size="16" />{{ t('settings.changePassword') }}</UiButton>
          </section>
        </template>
        <template v-if="section === 'appearance'">
          <section class="card settings-card settings-interface"><h2>{{ t('settings.appearance') }}</h2><FieldGrid :fields="appearance.filter(field => field.key !== 'density')" :model="draft as unknown as Record<string, unknown>" /></section>
          <section class="card settings-card"><h2>{{ t('settings.density') }}</h2><FieldGrid :fields="appearance.filter(field => field.key === 'density')" :model="draft as unknown as Record<string, unknown>" /></section>
        </template>
        <template v-if="section === 'modules'">
          <section v-for="(group, index) in [optionalModules.filter(item => !backgroundModules.some(background => background === item)), backgroundModules]" :key="index" class="card settings-card">
            <h2>{{ t(index ? 'moduleSettings.backgroundTitle' : 'moduleSettings.toolsTitle') }}</h2>
            <p class="muted">{{ t(index ? 'moduleSettings.backgroundHint' : 'moduleSettings.kept') }}</p>
            <div v-for="item in group" :key="item" class="module-setting">
              <component :is="moduleIcons[item]" :size="20" aria-hidden="true" />
              <label :for="`module-${item}`" class="module-setting-text">
                <strong>{{ t(`modules.${item}`) }}</strong>
                <small>{{ t(`moduleSettings.description.${item}`) }}</small>
                <small v-if="s.disableReason(item)" :id="`module-${item}-reason`" class="warning-text">{{ s.disableReason(item) }}</small>
              </label>
              <input :id="`module-${item}`" type="checkbox" :checked="!draft.disabled_modules.includes(item)" :disabled="!!s.disableReason(item)" :aria-label="t(`modules.${item}`)" :aria-describedby="s.disableReason(item) ? `module-${item}-reason` : undefined" @change="toggleModule(item, ($event.target as HTMLInputElement).checked)" />
            </div>
          </section>
        </template>
        <template v-if="section === 'terminal'">
          <section class="card settings-card"><h2>{{ t('settings.terminalLook') }}</h2><FieldGrid :fields="terminalFields.filter(field => field.kind !== 'checkbox')" :model="draft.terminal as unknown as Record<string, unknown>" /></section>
          <section class="card settings-card"><h2>{{ t('settings.behavior') }}</h2><FieldGrid :fields="terminalFields.filter(field => field.kind === 'checkbox')" :model="draft.terminal as unknown as Record<string, unknown>" /></section>
        </template>
        <template v-if="section === 'general'">
          <section class="card settings-card"><h2>{{ t('settings.behavior') }}</h2><FieldGrid :fields="general.slice(0, 3)" :model="draft as unknown as Record<string, unknown>" /><label class="check editor-backup-setting"><input type="checkbox" :checked="editorSettings.backup" @change="editorSettings.setBackup(($event.target as HTMLInputElement).checked)" />{{ t('editor.backupSetting') }}</label></section>
          <section class="card settings-card"><h2>{{ t('settings.updates') }}</h2><FieldGrid :fields="general.slice(3)" :model="draft as unknown as Record<string, unknown>" /><UiButton class="mt" :label="t('settings.updater')" :loading="updateBusy" @click="checkUpdates" /></section>
          <section class="card settings-card"><h2>{{ t('settings.debug') }}</h2><FieldGrid :fields="[{ key: 'debug_logging', label: 'settings.debugLogging', kind: 'checkbox' }]" :model="draft as unknown as Record<string, unknown>" /><p class="muted mt">{{ t('settings.debugHint') }}</p></section>
        </template>
        <template v-if="section === 'about'">
          <section class="card settings-card"><div class="about-brand"><BrandLogo decorative /><h2 class="sr-only">{{ t("app.brand") }}</h2></div><p>{{ t('settings.product') }}</p><p><a href="https://zibuu.net/" class="text-link about-link" :aria-label="t('settings.openZibuu')" @click.prevent="s.run(() => openUrl('https://zibuu.net/'))">{{ t('settings.zibuuWebsite') }} <ExternalLink :size="16" aria-hidden="true" /></a></p><p>{{ t('settings.zibuu') }}</p><div class="backup-actions"><UiButton :label="t('settings.diagnostics')" @click="diagnostics"><Copy :size="16" />{{ t('settings.diagnostics') }}</UiButton> <UiButton :label="t('settings.saveDiagnostics')" @click="saveDiagnostics"><Download :size="16" />{{ t('settings.saveDiagnostics') }}</UiButton></div><p class="muted mt">{{ t('settings.diagnosticsHint') }}</p></section>
          <section class="card settings-card">
<h2>{{ t('settings.installation') }}</h2><dl class="about-info">
            <dt>{{ t('app.version') }}</dt><dd class="mono">{{ s.info?.version }}</dd>
            <dt>{{ t('settings.os') }}</dt><dd>{{ s.info?.os }} {{ s.info?.arch }}</dd>
            <dt>{{ t('settings.dataDir') }}</dt><dd class="mono break">{{ s.info?.data_dir }}</dd>
            <dt>{{ t('settings.logDir') }}</dt><dd class="mono break">{{ s.info?.log_dir }}</dd>
          </dl>
</section>
        </template>
      </form>
    </div>
    <Modal v-if="change" :title="t('settings.changePassword')" @close="close"
      >
<form id="password-form" class="stack" @submit.prevent="password">
        <label class="field"
          ><span>{{ t("settings.currentPassword") }}</span
          ><input
            v-model="current"
            type="password"
            required
            autocomplete="current-password"
            autofocus /></label
        ><label class="field"
          ><span>{{ t("settings.nextPassword") }}</span
          ><input
            v-model="next"
            type="password"
            required
            minlength="8"
            autocomplete="new-password" /></label
        ><label class="field"
          ><span>{{ t("vault.confirmPassword") }}</span
          ><input
            v-model="repeat"
            type="password"
            required
            minlength="8"
            autocomplete="new-password"
        /></label>
        <p v-if="validation" role="alert" class="danger-text">
          {{ t(validation) }}
        </p>
      </form>
      <template #footer
        >
<UiButton :label="t('app.cancel')" @click="close" /><UiButton
          primary
          :label="t('app.save')"
          type="submit"
          form="password-form"
          :loading="busy" />
</template
    >
</Modal>
  </section>
</template>
