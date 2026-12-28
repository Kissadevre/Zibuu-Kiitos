<script setup lang="ts">
import EmptyState from "../components/EmptyState.vue";
import { copyText } from "../utils/ui";
import { ref, computed, onMounted, onBeforeUnmount } from "vue";
import { useI18n } from "vue-i18n";
import {
  KeyRound,
  Plus,
  Download,
  Copy,
  Fingerprint,
  ShieldCheck,
  Cpu,
  Upload,
  Pencil,
  Trash2,
} from "lucide-vue-next";
import {
  keys as api,
  type SshKey,
  type KeyAlgorithm,
  type KeyInspect,
  type AgentKey,
} from "../api";
import { useWorkspace } from "../stores/workspace";
import UiButton from "../components/UiButton.vue";
import Modal from "../components/Modal.vue";
const s = useWorkspace(),
  { t } = useI18n(),
  selectedId = ref(s.keys[0]?.id || ""),
  mode = ref<
    "generate" | "import" | "rename" | "private" | "deploy" | "delete" | null
  >(null);
const name = ref(""),
  algorithm = ref<KeyAlgorithm>("ed25519"),
  comment = ref(""),
  text = ref(""),
  fileToken = ref<string | null>(null),
  passphrase = ref(""),
  master = ref(""),
  keep = ref(false),
  inspected = ref<KeyInspect>(),
  needsPassphrase=ref(false),
  hostId = ref(""),
  busy = ref(false),
  agent = ref<AgentKey[]>([]),
  agentUnavailable = ref(false);
const selected = computed(
  () => s.keys.find((k) => k.id === selectedId.value) || s.keys[0],
);
let dialogGeneration=0;
function forgetPickedFile() {
  const token = fileToken.value;
  fileToken.value = null;
  if (token) void api.forgetFile(token).catch(e => s.error(e));
}
function clear() {
  dialogGeneration++;
  forgetPickedFile();
  text.value = "";
  fileToken.value = null;
  passphrase.value = "";
  master.value = "";
  inspected.value = undefined;
  keep.value = false;
  needsPassphrase.value=false;
}
function open(value: typeof mode.value) {
  clear();
  name.value = value === "rename" ? selected.value?.name || "" : "";
  algorithm.value = "ed25519";
  comment.value = "";
  hostId.value = s.selectedHostId;
  mode.value = value;
}
function close() {
  clear();
  mode.value = null;
}
async function run(action: () => Promise<void>) {
  busy.value = true;
  try {
    await action();
  } catch (e) {
    s.error(e);
  } finally {
    busy.value = false;
  }
}
async function pick() {
  await run(async () => {
    const generation=dialogGeneration;
    const file = await api.pickFile();
    if(file && (generation!==dialogGeneration || mode.value!=="import")){
      await api.forgetFile(file.token);
      return;
    }
    if (file) {
      // The key stays in the backend; only its token and name are known here.
      forgetPickedFile();
      fileToken.value = file.token;
      text.value = "";
      if (!name.value.trim()) name.value = file.name;
      inspected.value = undefined;
    }
  });
}
async function inspect() {
  await run(async () => {
    inspected.value = await api.inspect(text.value, passphrase.value || null, fileToken.value);
    needsPassphrase.value=inspected.value.needs_passphrase;
  });
}
async function submit() {
  await run(async () => {
    let result: SshKey | undefined;
    if (mode.value === "generate")
      result = await api.generate(
        name.value.trim(),
        algorithm.value,
        comment.value,
      );
    if (mode.value === "import") {
      if (!inspected.value || inspected.value.needs_passphrase) {
        await inspect();
        return;
      }
      result = await api.import(
        name.value.trim(),
        text.value,
        passphrase.value || null,
        keep.value,
        fileToken.value,
      );
      fileToken.value = null;
    }
    if (mode.value === "rename" && selected.value)
      result = await api.rename(selected.value.id, name.value.trim());
    if (mode.value === "private" && selected.value) {
      const path = await api.exportPrivate(
        selected.value.id,
        master.value,
        passphrase.value || null,
      );
      if (!path) return;
    }
    if (mode.value === "deploy" && selected.value)
      await api.deploy(selected.value.id, hostId.value);
    if (mode.value === "delete" && selected.value)
      await api.remove(selected.value.id);
    clear();
    await s.refresh();
    if (result) selectedId.value = result.id;
    s.notify(t("app.success"));
    close();
  });
  if (mode.value === "private") master.value = "";
}
async function copy(value: string) {
  await s.run(async () => {
    await copyText(value);
    s.notify(t("app.copied"));
  });
}
async function publicExport() {
  if (selected.value)
    await s.run(async () => {
      const path = await api.exportPublic(selected.value!.id);
      if (path) s.notify(t("app.success"));
    });
}
async function loadAgent() {
  agentUnavailable.value = false;
  try {
    agent.value = await api.agentKeys();
  } catch (e) {
    if (
      typeof e === "object" &&
      e &&
      "code" in e &&
      e.code === "ssh_agent_unavailable"
    )
      agentUnavailable.value = true;
    else s.error(e);
  }
}
onMounted(loadAgent);
onBeforeUnmount(clear);
</script>
<template>
  <section class="page-scroll keys-view">
    <header class="view-header">
      <div>
        <h1>{{ t("keys.title") }}</h1>
        <p>{{ t("keys.subtitle") }}</p>
      </div>
      <div v-if="s.keys.length" class="actions">
        <UiButton :label="t('portable.import')" @click="open('import')"
          >
<Download :size="17" />{{ t("portable.import") }}
</UiButton
        ><UiButton primary :label="t('keys.generate')" @click="open('generate')"
          >
<Plus :size="18" />{{ t("keys.generate") }}
</UiButton
        >
      </div>
    </header>
    <div class="keys-layout" :class="{ 'is-empty': !s.keys.length }">
      <div class="key-table">
        <div v-if="s.keys.length" class="table-frame">
          <table>
            <thead>
              <tr>
                <th>{{ t("app.name") }}</th>
                <th>{{ t("keys.algorithm") }}</th>
                <th>{{ t("keys.fingerprint") }}</th>
                <th>{{ t("keys.usedBy") }}</th>
              </tr>
            </thead>
            <tbody>
              <tr
                v-for="key in s.keys"
                :key="key.id"
                :class="{ selected: selected?.id === key.id }"
              >
                <td>
                  <button class="plain key-name" @click="selectedId = key.id">
                    <KeyRound :size="18" /><strong>{{ key.name }}</strong>
                  </button>
                </td>
                <td>{{ key.algorithm }} {{ key.bits }}</td>
                <td
                  class="mono fingerprint-cell"
                  :title="key.fingerprint_sha256"
                >
                  {{ key.fingerprint_sha256 }}
                </td>
                <td>{{ key.used_by.join(", ") || t("keys.unused") }}</td>
              </tr>
            </tbody>
          </table>
        </div>
        <EmptyState v-else module="keys" :title="t('keys.empty')">
          <UiButton primary :label="t('keys.generate')" @click="open('generate')" />
          <UiButton :label="t('portable.import')" @click="open('import')" />
        </EmptyState>
      </div>
      <aside v-if="selected" class="card key-detail">
        <h2><KeyRound :size="24" />{{ selected.name }}</h2>
        <span class="chip">{{ selected.algorithm }} {{ selected.bits }}</span>
        <p class="success-text flex-line">
          <ShieldCheck :size="17" />{{ t("app.protected") }}
        </p>
        <p
          v-if="
            selected.algorithm.toLowerCase().includes('rsa') &&
            selected.bits &&
            selected.bits < 2048
          "
          class="callout warning"
        >
          {{ t("keys.weak") }}
        </p>
        <div class="stack">
          <UiButton
            :label="t('keys.copyPublic')"
            @click="copy(selected.public_key)"
            >
<Copy :size="16" />{{ t("keys.copyPublic") }}
</UiButton
          ><UiButton
            :label="t('keys.copyFingerprint')"
            @click="copy(selected.fingerprint_sha256)"
            >
<Fingerprint :size="16" />{{ t("keys.copyFingerprint") }}
</UiButton
          ><UiButton :label="t('keys.deploy')" @click="open('deploy')"
            >
<Upload :size="16" />{{ t("keys.deploy") }}
</UiButton
          >
        </div>
        <div class="detail-section">
          <h3>{{ t("keys.usedBy") }}</h3>
          <p>{{ selected.used_by.join(", ") || t("keys.unused") }}</p>
        </div>
        <div class="detail-actions">
          <UiButton :label="t('keys.rename')" @click="open('rename')"
            >
<Pencil :size="15" />{{ t("keys.rename") }}
</UiButton
          ><UiButton
            :label="t('keys.exportPublic')"
            @click="publicExport"
          /><UiButton
            :label="t('keys.exportPrivate')"
            @click="open('private')"
          /><UiButton :label="t('app.delete')" danger @click="open('delete')"
            >
<Trash2 :size="15" />{{ t("app.delete") }}
</UiButton
          >
        </div>
      </aside>
    </div>
    <section class="card agent-section">
      <header>
        <h2><Cpu :size="24" />{{ t("keys.agent") }}</h2>
        <button class="plain text-link" @click="loadAgent">
          {{ t("app.refresh") }}
        </button>
      </header>
      <p class="muted">{{ t("keys.agentDescription") }}</p>
      <p v-if="agentUnavailable" class="callout">
        {{ t("keys.agentUnavailable") }}
      </p>
      <div v-else-if="agent.length" class="table-frame">
        <table>
          <thead>
            <tr>
              <th>{{ t("app.name") }}</th>
              <th>{{ t("keys.algorithm") }}</th>
              <th>{{ t("keys.fingerprint") }}</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="key in agent" :key="key.fingerprint_sha256">
              <td>
                <span class="flex-line"
                  ><KeyRound :size="17" />{{ key.comment }}</span
                >
              </td>
              <td>{{ key.algorithm }}</td>
              <td class="mono">{{ key.fingerprint_sha256 }}</td>
            </tr>
          </tbody>
        </table>
      </div>
      <p v-else class="empty-inline">{{ t("app.empty") }}</p>
    </section>
    <Modal
      v-if="mode"
      :title="
        mode === 'delete'
          ? t('app.deleteNamed', { name: selected?.name })
          : t(`keys.${mode === 'private' ? 'exportPrivate' : mode}`)
      "
      @close="close"
      >
<form id="key-form" class="stack" @submit.prevent="submit">
        <template
          v-if="mode === 'generate' || mode === 'import' || mode === 'rename'"
          >
<label class="field"
            ><span>{{ t("app.name") }}</span
            ><input v-model="name" required autofocus /></label>
</template
        ><template v-if="mode === 'generate'"
          >
<label class="field"
            ><span>{{ t("keys.algorithm") }}</span
            ><span class="select-control"><select v-model="algorithm">
              <option value="ed25519">{{ t("keys.ed25519") }}</option>
              <option value="rsa3072">{{ t("keys.rsa3072") }}</option>
              <option value="rsa4096">{{ t("keys.rsa4096") }}</option>
              <option value="ecdsa-p256">{{ t("keys.ecdsaP256") }}</option>
              <option value="ecdsa-p384">{{ t("keys.ecdsaP384") }}</option>
            </select></span></label
          ><label class="field"
            ><span>{{ t("keys.comment") }}</span
            ><input v-model="comment" /></label>
</template
        ><template v-if="mode === 'import'"
          >
<UiButton :label="t('app.pickFile')" @click="pick" /><label
            class="field"
            ><span>{{ t("keys.paste") }}</span
            ><textarea
              v-model="text"
              class="mono"
              rows="5"
              :required="!fileToken"
              :placeholder="fileToken ? name : undefined"
              autocomplete="off"
              @input="forgetPickedFile(); inspected = undefined"
            /></label
          ><template v-if="needsPassphrase"
            >
<p class="callout">{{ t("keys.encrypted") }}</p>
            <label class="field"
              ><span>{{ t("keys.passphrase") }}</span
              ><input
                v-model="passphrase"
                type="password"
                required
                autocomplete="off"
                @input="inspected = undefined" /></label>
</template
          ><UiButton
            :label="t('keys.inspect')"
            :disabled="!text && !fileToken"
            @click="inspect"
          />
          <p
            v-if="inspected?.info && !inspected.needs_passphrase"
            class="success-text"
          >
            {{ t("keys.inspected") }} · {{ inspected.info.algorithm
            }}<span class="mono break">{{
              inspected.info.fingerprint_sha256
            }}</span>
          </p>
          <label class="check"
            ><input v-model="keep" type="checkbox" />{{
              t("keys.keepPassphrase")
            }}</label
          >
</template
        ><template v-if="mode === 'private'"
          >
<p class="callout warning">{{ t("keys.exportWarning") }}</p>
          <label class="field"
            ><span>{{ t("keys.masterPassword") }}</span
            ><input
              v-model="master"
              type="password"
              required
              minlength="8"
              autocomplete="current-password"
              autofocus /></label
          ><label class="field"
            ><span>{{ t("keys.newPassphrase") }}</span
            ><input
              v-model="passphrase"
              type="password"
              autocomplete="new-password" /></label>
</template
        ><template v-if="mode === 'deploy'"
          >
<p>{{ t("keys.deployWarning") }}</p>
          <label class="field"
            ><span>{{ t("keys.host") }}</span
            ><span class="select-control"><select v-model="hostId" required>
              <option value="">{{ t("app.select") }}</option>
              <option v-for="host in s.hosts" :key="host.id" :value="host.id">
                {{ host.name }}
              </option>
            </select></span></label
          >
</template
        ><template v-if="mode === 'delete'"
          >
<p>{{ t("app.deleteWarning") }}</p>
          <p v-if="selected?.used_by.length" class="callout warning">
            {{ t("keys.deleteUsed", { names: selected.used_by.join(", ") }) }}
          </p>
</template
        >
      </form>
      <template #footer
        >
<UiButton :label="t('app.cancel')" @click="close" /><UiButton
          :primary="mode !== 'delete'"
          :danger="mode === 'delete'"
          type="submit"
          form="key-form"
          :loading="busy"
          :disabled="
            mode === 'import' && (!inspected || inspected.needs_passphrase)
          "
          :label="
            t(
              mode === 'delete'
                ? 'app.delete'
                : mode === 'deploy'
                  ? 'keys.deploy'
                  : mode === 'private'
                    ? 'portable.export'
                    : mode === 'generate' ? 'app.generate' : mode === 'import' ? 'portable.import' : 'app.save',
            )
          " />
</template
    >
</Modal>
  </section>
</template>
