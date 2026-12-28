<script setup lang="ts">
import { ref, watch, computed } from "vue";
import { useI18n } from "vue-i18n";
import {
  Upload,
  FileJson,
  ShieldCheck,
  FileSpreadsheet,
  CheckCircle2,
} from "lucide-vue-next";
import {
  portable,
  type Section,
  type ConflictStrategy,
  type ImportReport,
  type SshConfigParse,
  type CsvParse,
  type KnownHostsImport,
} from "../api";
import { useWorkspace } from "../stores/workspace";
import { useOperations } from '../stores/operations';
import { useVnc } from '../stores/vnc';
import { useMinecraft } from '../stores/minecraft';
import UiButton from "../components/UiButton.vue";
const exportSections: Section[] = ['groups', 'hosts', 'identities', 'port_forwards', 'monitors', 'snippets', 'automations', 'zabbix_servers', 'desktops', 'minecraft_servers'];
const operations = useOperations(), vnc = useVnc(), minecraft = useMinecraft();
const props = defineProps<{ initial?: "ssh" | "json" | "csv" | "known" }>(),
  s = useWorkspace(),
  { t } = useI18n(),
  kind = ref(props.initial || "json"),
  strategy = ref<ConflictStrategy>("skip"),
  text = ref(""),
  filename = ref(""),
  report = ref<ImportReport>(),
  ssh = ref<SshConfigParse>(),
  csv = ref<CsvParse>(),
  known = ref<KnownHostsImport>(),
  selected = ref<string[]>([]),
  groupId = ref(""),
  importKeys = ref(false),
  busy = ref(false),
  done = ref(false),
  sections = ref<Section[]>([...exportSections]);
const needsHosts = computed(() => !sections.value.includes('hosts') && sections.value.some(section => ['port_forwards', 'monitors', 'automations', 'desktops', 'minecraft_servers'].includes(section)));
const counts = computed<Partial<Record<Section, number>>>(() => ({
  groups: s.groups.length, hosts: s.hosts.length, identities: s.identities.length, port_forwards: s.forwards.length,
  ...(operations.monitorsLoaded ? { monitors: operations.monitors.length } : {}),
  ...(operations.problemsLoaded ? { zabbix_servers: operations.problems.length } : {}),
  ...(vnc.loaded ? { desktops: vnc.desktops.length + vnc.mosaics.length } : {}),
  ...(minecraft.loaded ? { minecraft_servers: minecraft.servers.length } : {}),
}));
function reset() {
  text.value = "";
  filename.value = "";
  report.value = undefined;
  ssh.value = undefined;
  csv.value = undefined;
  known.value = undefined;
  done.value = false;
  selected.value = [];
}
watch(kind, reset);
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
async function preview() {
  await run(async () => {
    done.value = false;
    if (kind.value === "json")
      report.value = await portable.importKiitos(
        text.value,
        strategy.value,
        true,
      );
    if (kind.value === "csv") {
      csv.value = await portable.parseCsv(text.value);
      selected.value = csv.value.hosts.map((h) => h.name);
    }
  });
}
async function pick() {
  await run(async () => {
    const file = await portable.pickFile(
      kind.value === "csv" ? "csv" : "kiitos",
    );
    if (file) {
      text.value = file.text;
      filename.value = file.name;
      done.value = false;
      if (kind.value === "json")
        report.value = await portable.importKiitos(
          text.value,
          strategy.value,
          true,
        );
      else {
        csv.value = await portable.parseCsv(text.value);
        selected.value = csv.value.hosts.map((h) => h.name);
      }
    }
  });
}
async function read(pick: boolean) {
  await run(async () => {
    if (kind.value === "known") {
      known.value = (await portable.importKnownHosts(pick)) || undefined;
      done.value = !!known.value;
      await s.refresh();
    } else {
      ssh.value = (await portable.readSshConfig(pick)) || undefined;
      selected.value = ssh.value?.hosts.map((h) => h.alias) || [];
    }
  });
}
async function apply() {
  await run(async () => {
    if (kind.value === "json")
      report.value = await portable.importKiitos(
        text.value,
        strategy.value,
        false,
      );
    if (kind.value === "ssh" && ssh.value)
      report.value = await portable.applySshConfig(
        ssh.value.hosts.filter((h) => selected.value.includes(h.alias)),
        importKeys.value,
        groupId.value || null,
      );
    if (kind.value === "csv" && csv.value)
      report.value = await portable.applyCsv(
        csv.value.hosts.filter((h) => selected.value.includes(h.name)),
        strategy.value,
      );
    await s.refresh();
    done.value = true;
    s.notify(t("portable.result"));
  });
}
async function exportFile() {
  await run(async () => {
    const path = await portable.exportToFile(sections.value);
    if (path) s.notify(t("app.success"));
  });
}
watch(strategy, () => {
  if (kind.value === "json" && text.value && !done.value) void preview();
});
</script>
<template>
  <section class="page-scroll portable-view">
    <header class="view-header">
      <div>
        <h1>{{ t("portable.title") }}</h1>
        <p>{{ t("portable.subtitle") }}</p>
      </div>
    </header>
    <div class="portable-layout">
      <section class="card">
        <h2>{{ t("portable.import") }}</h2>
        <div
          class="segmented"
          role="tablist"
          :aria-label="t('portable.import')"
        >
          <button
            v-for="value in ['json', 'ssh', 'csv', 'known'] as const"
            :key="value"
            role="tab"
            :aria-selected="kind === value"
            :class="{ selected: kind === value }"
            @click="kind = value"
          >
            {{ t(`portable.${value}`) }}
          </button>
        </div>
        <template v-if="kind === 'json' || kind === 'csv'"
          >
<div class="import-drop">
            <FileJson v-if="kind === 'json'" :size="36" /><FileSpreadsheet
              v-else
              :size="36"
            />
            <p>{{ t("portable.selectFile") }}</p>
            <UiButton
              :label="t('app.pickFile')"
              :loading="busy"
              @click="pick"
            /><button
              v-if="kind === 'csv'"
              class="plain text-link"
              @click="s.run(() => portable.saveCsvTemplate())"
            >
              {{ t("portable.template") }}
            </button>
          </div>
          <p v-if="filename" class="muted">
            {{ t("portable.file", { name: filename }) }}
          </p>
          <label class="field"
            ><span>{{ t("portable.strategy") }}</span
            ><span class="select-control"><select v-model="strategy" :disabled="done">
              <option
                v-for="value in ['skip', 'replace', 'duplicate']"
                :key="value"
                :value="value"
              >
                {{ t(`portable.${value}`) }}
              </option>
            </select></span></label
          >
</template
        ><template v-else
          >
<div class="actions mt">
            <UiButton
              :label="t('portable.readDefault')"
              :loading="busy"
              @click="read(false)"
            /><UiButton
              :label="t('portable.chooseOther')"
              :loading="busy"
              @click="read(true)"
            />
          </div>
          <template v-if="kind === 'ssh'"
            >
<label class="field mt"
              ><span>{{ t("portable.targetGroup") }}</span
              ><span class="select-control"><select v-model="groupId">
                <option value="">{{ t("app.none") }}</option>
                <option
                  v-for="group in s.groups"
                  :key="group.id"
                  :value="group.id"
                >
                  {{ group.name }}
                </option>
              </select></span></label
            ><label class="check mt"
              ><input v-model="importKeys" type="checkbox" />{{
                t("portable.importKeys")
              }}</label
            >
            <p v-if="ssh?.ignored_patterns.length" class="callout warning">
              {{
                t("portable.ignored", {
                  patterns: ssh.ignored_patterns.join(", "),
                })
              }}
            </p>
</template
          >
</template
        >
        <div v-if="ssh || csv" class="import-preview">
          <h3>{{ t("portable.preview") }}</h3>
          <div class="table-frame">
            <table>
              <thead>
                <tr>
                  <th>{{ t("app.select") }}</th>
                  <th>{{ t("hosts.host") }}</th>
                  <th>{{ t("hosts.address") }}</th>
                  <th>{{ t("hosts.username") }}</th>
                </tr>
              </thead>
              <tbody>
                <template v-if="ssh"
                  >
<tr v-for="host in ssh.hosts" :key="host.alias">
                    <td>
                      <input
                        v-model="selected"
                        type="checkbox"
                        :value="host.alias"
                        :aria-label="host.alias"
                        :disabled="done"
                      />
                    </td>
                    <td>{{ host.alias }}</td>
                    <td class="mono">{{ host.host_name }}</td>
                    <td>{{ host.user }}</td>
                  </tr>
</template
                ><template v-if="csv"
                  >
<tr v-for="host in csv.hosts" :key="host.name">
                    <td>
                      <input
                        v-model="selected"
                        type="checkbox"
                        :value="host.name"
                        :aria-label="host.name"
                        :disabled="done"
                      />
                    </td>
                    <td>{{ host.name }}</td>
                    <td class="mono">{{ host.address }}</td>
                    <td>{{ host.username }}</td>
                  </tr>
</template
                >
              </tbody>
            </table>
          </div>
          <p class="muted">
            {{ t("portable.selected", { count: selected.length }) }}
          </p>
          <ul v-if="csv?.errors.length" class="callout danger">
            <li v-for="error in csv.errors" :key="error">{{ error }}</li>
          </ul>
        </div>
        <section v-if="report" class="import-preview">
          <h3>{{ t(done ? "portable.result" : "portable.preview") }}</h3>
          <div class="report-counts">
            <div
              v-for="key in [
                'created',
                'updated',
                'skipped',
                'conflicts',
              ] as const"
              :key="key"
            >
              <strong>{{ report[key].length }}</strong
              ><span>{{ t(`portable.${key}`) }}</span>
            </div>
          </div>
          <details
            v-for="key in [
              'created',
              'updated',
              'skipped',
              'conflicts',
              'warnings',
              'needs_secret',
            ] as const"
            v-show="report[key].length"
            :key="key"
            class="report-detail"
            :open="key === 'warnings' || key === 'needs_secret'"
          >
            <summary>
              {{ t(`portable.${key}`) }} ({{ report[key].length }})
            </summary>
            <ul>
              <li v-for="value in report[key]" :key="value">{{ value }}</li>
            </ul>
          </details>
        </section>
        <div v-if="known" class="report-counts">
          <div
            v-for="key in ['added', 'existing', 'hashed', 'invalid'] as const"
            :key="key"
          >
            <strong>{{ known[key] }}</strong
            ><span>{{ t(`portable.${key}`) }}</span>
          </div>
        </div>
        <p v-if="done" class="success-text flex-line">
          <CheckCircle2 :size="18" />{{ t("portable.result") }}
        </p>
        <UiButton
          v-if="(report || ssh || csv) && !done"
          class="mt"
          primary
          :label="t('portable.apply')"
          :loading="busy"
          :disabled="
            (kind !== 'json' && !selected.length) || !!csv?.errors.length
          "
          @click="apply"
        />
      </section>
      <aside class="card export-panel">
        <h2><Upload :size="21" />{{ t("portable.export") }}</h2>
        <p class="muted">{{ t("portable.sections") }}</p>
        <div class="actions export-selection">
          <UiButton :label="t('portable.all')" @click="sections = [...exportSections]" />
          <UiButton :label="t('portable.none')" @click="sections = []" />
        </div>
        <label
          v-for="section in exportSections"
          :key="section"
          class="check"
          ><input v-model="sections" type="checkbox" :value="section" :aria-label="t(`portable.${section}`)" />{{
            t(`portable.${section}`)
          }}<span v-if="counts[section] !== undefined" class="count">{{ counts[section] }}</span></label
        >
        <p v-if="needsHosts" class="callout" role="note">{{ t('portable.hostsHint') }}</p>
        <p class="callout">
          <ShieldCheck :size="20" /><span>{{ t("portable.noSecrets") }}</span>
        </p>
        <UiButton
          :label="t('portable.export')"
          :disabled="!sections.length"
          :loading="busy"
          @click="exportFile"
        />
      </aside>
    </div>
  </section>
</template>
