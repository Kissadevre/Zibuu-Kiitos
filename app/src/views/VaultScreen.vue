<script setup lang="ts">
import { ref, computed, onBeforeUnmount } from "vue";
import { useI18n } from "vue-i18n";
import {
  LockKeyhole,
  Eye,
  EyeOff,
  ShieldCheck,
  Download,
  Sun,
  Moon,
  Monitor,
  ArrowRight,
  AlertTriangle,
} from "lucide-vue-next";
import { useWorkspace } from "../stores/workspace";
import { useBackup } from "../stores/backup";
import { portable } from "../api";
import UiButton from "../components/UiButton.vue";
import BrandLogo from "../components/BrandLogo.vue";
import LanguageSelect from "../components/LanguageSelect.vue";
const languageBusy = ref(false);
async function language(value: string) {
  if (!s.settings || languageBusy.value) return;
  languageBusy.value = true;
  try { await s.saveSettings({ ...s.settings, language: value }); }
  catch (e) { s.error(e); }
  finally { languageBusy.value = false; }
}
const emit = defineEmits<{ import: [] }>(),
  s = useWorkspace(),
  { t } = useI18n();
const b = useBackup();
const password = ref(""),
  repeat = ref(""),
  remember = ref(false),
  show = ref(false),
  step = ref(1),
  validation = ref(""),
  pending = ref(false);
const creating = computed(() => !s.vault.exists);
const strength = computed(() =>
  password.value.length < 8
    ? 1
    : password.value.length >= 14 &&
        /[A-Z]/.test(password.value) &&
        /[^a-zA-Z]/.test(password.value)
      ? 3
      : 2,
);
async function submit() {
  validation.value = "";
  if (password.value.length < 8) {
    validation.value = "vault.minimum";
    return;
  }
  if (creating.value && password.value !== repeat.value) {
    validation.value = "vault.mismatch";
    return;
  }
  const wasCreating = creating.value;
  try {
    await s.authenticated(password.value, remember.value);
    if (wasCreating) step.value = 2;
  } catch (e) {
    s.error(e);
  } finally {
    password.value = "";
    repeat.value = "";
  }
}
async function importKnown() {
  pending.value = true;
  await s.run(async () => {
    const r = await portable.importKnownHosts(false);
    if (r) s.notify(t("portable.result"), `${t("portable.added")}: ${r.added}`);
  });
  pending.value = false;
}
async function finish() {
  if (!s.settings) return;
  pending.value = true;
  await s.run(async () => {
    await s.saveSettings({ ...s.settings!, onboarding_done: true });
    await s.refresh();
  });
  pending.value = false;
}
function theme(value: string) {
  if (s.settings)
    void s.run(() => s.saveSettings({ ...s.settings!, theme: value }));
}
onBeforeUnmount(() => {
  password.value = "";
  repeat.value = "";
});
</script>
<template>
  <main class="vault-screen" data-testid="vault-screen">
    <section class="vault-card">
      <div class="brand">
        <BrandLogo />
      </div>
      <LanguageSelect class="vault-language" v-if="creating && !s.vault.unlocked && s.settings" :model-value="s.settings.language" :disabled="languageBusy" @update:model-value="language" />
      <template v-if="!s.vault.unlocked"
        >
<p v-if="creating" class="eyebrow">
          {{ t("vault.step", { step: 1 }) }}
        </p>
        <h1>{{ t(creating ? "vault.create" : "vault.unlock") }}</h1>
        <p class="vault-subtitle">
          {{ t(creating ? "vault.createDescription" : "app.subtitle") }}
        </p>
        <form @submit.prevent="submit">
          <label class="field"
            ><span>{{ t("vault.password") }}</span>
            <div class="password-field">
              <input
                v-model="password"
                :type="show ? 'text' : 'password'"
                required
                minlength="8"
                :autocomplete="creating ? 'new-password' : 'current-password'"
                autofocus
                :aria-label="t('vault.password')"
              /><button
                type="button"
                class="plain"
                :aria-label="
                  t(show ? 'vault.hidePassword' : 'vault.showPassword')
                "
                @click="show = !show"
              >
                <EyeOff v-if="show" :size="18" /><Eye v-else :size="18" />
              </button></div></label
          ><template v-if="creating"
            >
<div
              class="strength"
              role="meter"
              :aria-label="t('vault.strength')"
              aria-valuemin="0"
              aria-valuemax="3"
              :aria-valuenow="password ? strength : 0"
            >
              <span
                v-for="i in 3"
                :key="i"
                :class="{ filled: password && strength >= i }"
              />
            </div>
            <small class="muted">{{
              t(
                password
                  ? `vault.${["weak", "medium", "strong"][strength - 1]}`
                  : "vault.minimum",
              )
            }}</small
            ><label class="field mt"
              ><span>{{ t("vault.confirmPassword") }}</span
              ><input
                v-model="repeat"
                type="password"
                autocomplete="new-password"
                required
                minlength="8"
            /></label>
            <div class="callout warning">
              <AlertTriangle :size="18" /><span>{{ t("vault.warning") }}</span>
            </div>
</template
          ><label v-if="s.vault.keyring_available" class="check remember"
            ><input v-model="remember" type="checkbox" /><span
              >{{ t("vault.remember")
              }}<small>{{ t("vault.rememberHint") }}</small></span
            ></label
          >
          <p v-if="validation" role="alert" class="danger-text">
            {{ t(validation) }}
          </p>
          <UiButton
            type="submit"
            class="w-full"
            primary
            :label="t(creating ? 'vault.create' : 'vault.unlockAction')"
            :loading="s.busy"
            >
<LockKeyhole :size="18" />{{
              t(creating ? "vault.create" : "vault.unlockAction")
            }}
</UiButton
          >
        </form>
        <UiButton v-if="creating" class="w-full mt" :label="t('backup.onboarding')" :loading="b.busy" @click="b.pick" />
</template
      ><template v-else-if="!s.settings?.onboarding_done"
        >
<p class="eyebrow">{{ t("vault.step", { step }) }}</p>
        <h1>
          {{ t(step === 2 ? "vault.importTitle" : "vault.appearanceTitle") }}
        </h1>
        <p class="vault-subtitle">
          {{
            t(
              step === 2
                ? "vault.importDescription"
                : "vault.appearanceDescription",
            )
          }}
        </p>
        <div v-if="step === 2" class="stack">
          <UiButton :label="t('vault.sshImport')" @click="emit('import')"
            >
<Download :size="18" />{{ t("vault.sshImport") }}
</UiButton
          ><UiButton
            :label="t('vault.knownImport')"
            :loading="pending"
            @click="importKnown"
          /><UiButton primary :label="t('app.continue')" @click="step = 3"
            >
<ArrowRight :size="18" />{{ t("app.continue") }}
</UiButton
          >
        </div>
        <template v-else
          >
<div class="theme-choices">
            <button
              v-for="value in ['system', 'light', 'dark']"
              :key="value"
              :class="[
                'theme-choice',
                { selected: s.settings?.theme === value },
              ]"
              @click="theme(value)"
            >
              <Monitor v-if="value === 'system'" /><Sun
                v-else-if="value === 'light'"
              /><Moon v-else /><span>{{ t(`settings.${value}`) }}</span>
            </button>
          </div>
          <label v-if="s.settings" class="check remember"
            ><input v-model="s.settings.close_to_tray" type="checkbox" />{{
              t("settings.tray")
            }}</label
          ><UiButton
            primary
            class="w-full"
            :label="t('vault.finish')"
            :loading="pending"
            @click="finish" />
</template
      >
</template>
      <p class="privacy"><ShieldCheck :size="17" />{{ t("vault.privacy") }}</p>
    </section>
  </main>
</template>
