<script setup lang="ts">
import { ref, watch, nextTick, onBeforeUnmount } from "vue";
import { useI18n } from "vue-i18n";
import { ShieldQuestion, ShieldAlert, KeyRound } from "lucide-vue-next";
import { useWorkspace } from "../stores/workspace";
import type { PromptAnswer } from "../api";
import Modal from "./Modal.vue";
import UiButton from "./UiButton.vue";
const s = useWorkspace(),
  { t } = useI18n(),
  secret = ref(""),
  remember = ref(false),
  busy = ref(false),
  reject = ref<InstanceType<typeof UiButton>>();
watch(
  () => s.prompts[0]?.request_id,
  async () => {
    secret.value = "";
    remember.value = false;
    await nextTick();
    (reject.value?.$el as HTMLElement | undefined)?.focus();
  },
  { immediate: true },
);
async function answer(value: PromptAnswer) {
  busy.value = true;
  try {
    await s.answer(value);
  } catch (e) {
    s.error(e);
  } finally {
    secret.value = "";
    busy.value = false;
  }
}
function cancel() {
  const p = s.prompts[0];
  if (p)
    void answer(
      p.kind === "host_key"
        ? { kind: "host_key", decision: "reject" }
        : { kind: "secret", value: null, remember: false },
    );
}
onBeforeUnmount(() => (secret.value = ""));
</script>
<template>
  <Modal
    v-if="s.prompts[0]"
    :title="
      t(
        s.prompts[0].kind === 'host_key'
          ? s.prompts[0].status.status === 'changed'
            ? 'prompt.changed'
            : 'prompt.hostKey'
          : `prompt.${s.prompts[0].what}`,
      )
    "
    @close="cancel"
    >
<template v-if="s.prompts[0].kind === 'host_key'"
      >
<div
        class="prompt-icon"
        :class="{ 'danger-text': s.prompts[0].status.status === 'changed' }"
      >
        <ShieldAlert
          v-if="s.prompts[0].status.status === 'changed'"
          :size="34"
        /><ShieldQuestion v-else :size="34" />
      </div>
      <p
        :class="{ 'callout danger': s.prompts[0].status.status === 'changed' }"
      >
        {{
          t(
            s.prompts[0].status.status === "changed"
              ? "prompt.changedWarning"
              : "prompt.hostKeyDescription",
          )
        }}
      </p>
      <dl class="prompt-info">
        <dt>{{ t("hosts.address") }}</dt>
        <dd class="mono">
          {{ s.prompts[0].info.host }}:{{ s.prompts[0].info.port }}
        </dd>
        <template v-if="s.prompts[0].status.status === 'changed'"
          >
<dt>{{ t("prompt.previous") }}</dt>
          <dd class="mono fingerprint">
            {{ s.prompts[0].status.previous_fingerprint }}
          </dd>
</template
        >
        <dt>{{ t("prompt.current") }}</dt>
        <dd class="mono fingerprint">
          {{ s.prompts[0].info.fingerprint_sha256 }}
        </dd>
      </dl>
</template
    >
    <form
      v-else
      id="prompt-form"
      class="stack"
      @submit.prevent="answer({ kind: 'secret', value: secret, remember })"
    >
      <KeyRound :size="28" />
      <p>
        {{
          t("prompt.credentialDescription", {
            username: s.prompts[0].username,
            host: s.prompts[0].host,
          })
        }}
      </p>
      <label class="field"
        ><span>{{ t(`prompt.${s.prompts[0].what}`) }}</span
        ><input
          v-model="secret"
          type="password"
          autocomplete="off"
          required
          autofocus /></label
      ><label v-if="s.prompts[0].what === 'password'" class="check"
        ><input v-model="remember" type="checkbox" />{{
          t("prompt.remember")
        }}</label
      >
    </form>
    <p v-if="s.prompts.length > 1" class="muted">
      {{ t("prompt.queue", { position: s.prompts.length - 1 }) }}
    </p>
    <template #footer
      >
<template v-if="s.prompts[0].kind === 'host_key'"
        >
<UiButton
          ref="reject"
          :label="t('prompt.reject')"
          :disabled="busy"
          @click="cancel" /><UiButton
          :label="t('prompt.once')"
          :disabled="busy"
          @click="answer({ kind: 'host_key', decision: 'once' })" /><UiButton
          :label="t('prompt.always')"
          primary
          :disabled="busy"
          @click="answer({ kind: 'host_key', decision: 'always' })" />
</template
      ><template v-else
        >
<UiButton :label="t('app.cancel')" @click="cancel" /><UiButton
          primary
          type="submit"
          form="prompt-form"
          :label="t('prompt.connect')"
          :loading="busy" />
</template>
</template
  >
</Modal>
</template>
