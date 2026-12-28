<script setup lang="ts">
import { MAX_PANES } from "../utils/workspaceLayout";
import { uiId } from "../utils/ui";
import { ref, computed } from "vue";
import { useI18n } from "vue-i18n";
import { Columns2, Rows2, Radio } from "lucide-vue-next";
import { useWorkspace, type WorkspaceTab } from "../stores/workspace";
import TerminalSnippets from "../components/TerminalSnippets.vue";
import TerminalPane from "../components/TerminalPane.vue";
import UiButton from "../components/UiButton.vue";
import Modal from "../components/Modal.vue";
const props = defineProps<{ tab: WorkspaceTab }>(),
  s = useWorkspace(),
  { t } = useI18n(),
  split = ref<"horizontal" | "vertical" | null>(null),
  hostId = ref("");
const focused=ref(props.tab.panes?.[0]?.id||'');
const paneRefs=new Map<string,InstanceType<typeof TerminalPane>>();
function setPane(id:string,el:unknown){if(el)paneRefs.set(id,el as InstanceType<typeof TerminalPane>);else paneRefs.delete(id)}
function insertSnippet(data:string){paneRefs.get(focused.value)?.insert(data)}
const focusedPane=computed(()=>props.tab.panes?.find(p=>p.id===focused.value));
const broadcastIds = computed(
  () =>
    props.tab.panes
      ?.filter((p) => props.tab.included?.includes(p.id) && p.sessionId)
      .map((p) => p.sessionId!) || [],
);
function add() {
  if (!split.value || (props.tab.panes?.length || 0) >= MAX_PANES) return;
  props.tab.direction = split.value;
  props.tab.panes?.push({
    id: uiId(),
    hostId: hostId.value || null,
    title: s.hosts.find((h) => h.id === hostId.value)?.name || t("app.local"),
  });
  split.value = null;
}
function toggle(id: string) {
  props.tab.included = props.tab.included?.includes(id)
    ? props.tab.included.filter((x) => x !== id)
    : [...(props.tab.included || []), id];
}
function broadcast() {
  props.tab.broadcast = !props.tab.broadcast;
  if (props.tab.broadcast)
    props.tab.included = props.tab.panes?.map((p) => p.id) || [];
}
function close(id: string) {
  if(focused.value===id)focused.value=props.tab.panes?.find(p=>p.id!==id)?.id||"";
  props.tab.panes = props.tab.panes?.filter((p) => p.id !== id);
  props.tab.included = props.tab.included?.filter((p) => p !== id);
  if (!props.tab.panes?.length) void s.closeTab(props.tab.id);
}
</script>
<template>
  <section class="terminal-view">
    <header class="view-header terminal-toolbar">
      <h1>
        {{ t("terminal.title") }}
        <small
          >· {{ t("terminal.panes", { count: tab.panes?.length || 0 }) }}</small
        >
      </h1>
      <div class="actions">
        <TerminalSnippets :target-name="focusedPane?.title || ''" :disabled="!focusedPane?.sessionId" :broadcast="!!tab.broadcast && !!tab.included?.includes(focused) && broadcastIds.length>1" @insert="insertSnippet" />
        <UiButton
          :label="t('terminal.splitH')"
          :disabled="(tab.panes?.length || 0) >= MAX_PANES"
          @click="
            split = 'horizontal';
            hostId = tab.panes?.[0]?.hostId || '';
          "
          >
<Rows2 :size="16" />{{ t("terminal.splitH") }}
</UiButton
        ><UiButton
          :label="t('terminal.splitV')"
          :disabled="(tab.panes?.length || 0) >= MAX_PANES"
          @click="
            split = 'vertical';
            hostId = tab.panes?.[0]?.hostId || '';
          "
          >
<Columns2 :size="16" />{{ t("terminal.splitV") }}
</UiButton
        ><UiButton
          :label="t('terminal.broadcast')"
          :aria-pressed="tab.broadcast"
          @click="broadcast"
          >
<Radio :size="16" />{{ t("terminal.broadcast") }}
</UiButton
        >
      </div>
    </header>
    <div v-if="tab.broadcast" class="broadcast-banner" role="status">
      <Radio :size="24" />
      <div>
        <strong>{{
          t("terminal.broadcastActive", { count: tab.included?.length || 0 })
        }}</strong>
        <p>
          {{
            t(
              (tab.included?.length || 0) > 1
                ? "terminal.broadcastWarning"
                : "terminal.selectPanes",
            )
          }}
        </p>
      </div>
      <UiButton :label="t('terminal.disable')" @click="tab.broadcast = false" />
    </div>
    <div class="terminal-panes" :class="tab.direction">
      <TerminalPane
        v-for="pane in tab.panes"
        :key="pane.id"
        :ref="el => setPane(pane.id,el)"
        @focusin="focused=pane.id"
        @pointerdown="focused=pane.id"
        :pane="pane"
        :broadcast-ids="broadcastIds"
        :included="!!tab.included?.includes(pane.id)"
        :broadcast="!!tab.broadcast"
        @session="pane.sessionId = $event"
        @toggle="toggle(pane.id)"
        @close="close(pane.id)"
      />
    </div>
    <Modal v-if="split" :title="t('terminal.split')" @close="split = null"
      >
<form id="split-form" @submit.prevent="add">
        <label class="field"
          ><span>{{ t("terminal.splitHost") }}</span
          ><span class="select-control"><select v-model="hostId">
            <option value="">{{ t("terminal.splitLocal") }}</option>
            <option v-for="host in s.hosts" :key="host.id" :value="host.id">
              {{ host.name }}
            </option>
          </select></span></label
        >
      </form>
      <template #footer
        >
<UiButton :label="t('app.cancel')" @click="split = null" /><UiButton
          primary
          :label="t('terminal.split')"
          type="submit"
          form="split-form" />
</template
    >
</Modal>
  </section>
</template>
