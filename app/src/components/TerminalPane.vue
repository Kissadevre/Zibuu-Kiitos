<script setup lang="ts">
import { terminalExitBuffer, useWebglRenderer } from "../utils/terminal";
import { copyText } from "../utils/ui";
import { onMounted, onBeforeUnmount, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { Terminal as Xterm, type ITheme } from "@xterm/xterm";
import { FitAddon } from "@xterm/addon-fit";
import { SearchAddon } from "@xterm/addon-search";
import { WebLinksAddon } from "@xterm/addon-web-links";
import { Unicode11Addon } from "@xterm/addon-unicode11";

import { openUrl } from "@tauri-apps/plugin-opener";
import { X, Search, Terminal, Radio } from "lucide-vue-next";
import { useWorkspace, type Pane } from "../stores/workspace";
import { terminal, events, forwards, type TerminalHandle } from "../api";
import { terminalThemes } from "../theme/tokens";
import Modal from "./Modal.vue";
import UiButton from "./UiButton.vue";
const props = defineProps<{
    pane: Pane;
    broadcastIds: string[];
    included: boolean;
    broadcast: boolean;
  }>(),
  emit = defineEmits<{ close: []; session: [string]; toggle: [] }>(),
  s = useWorkspace(),
  { t, locale } = useI18n();
function translateTerminal() {
  Xterm.strings.promptLabel = t("terminal.promptLabel");
  Xterm.strings.tooMuchOutput = t("terminal.tooMuchOutput");
  term?.textarea?.setAttribute("aria-label", t("terminal.promptLabel"));
}
watch(locale, translateTerminal);
const container = ref<HTMLElement>(),
  query = ref(""),
  searching = ref(false),
  state = ref<"connecting" | "connected" | "ended">("connecting"),
  exitCode = ref<number | null>(null),
  paste = ref("");
let term: Xterm | undefined,
  handle: TerminalHandle | undefined,
  observer: ResizeObserver | undefined,
  disposed = false,
  resizeFrame = 0,
  lastSize = "",
  unlisten: (() => void) | undefined,
  reconnectTimer: ReturnType<typeof setTimeout> | undefined;
const fit = new FitAddon(),
  search = new SearchAddon();
function options() {
  const p = s.settings!.terminal;
  return {
    fontFamily: `"${p.font_family}", monospace`,
    fontSize: p.font_size,
    theme: (terminalThemes[p.theme] || terminalThemes["zibuu-night"]) as ITheme,
    cursorBlink: p.cursor_blink,
    cursorStyle: (["block", "underline", "bar"].includes(p.cursor_style)
      ? p.cursor_style
      : "block") as "block" | "underline" | "bar",
    scrollback: p.scrollback,
  };
}
defineExpose({ insert: (data: string) => { write(data); term?.focus(); } });
const exits = terminalExitBuffer((e) => {
  state.value = "ended";
  exitCode.value = e.code;
  emit("session", "");
  if (!disposed && s.settings?.terminal.auto_reconnect && s.vault.unlocked && e.code !== 0)
    reconnectTimer = setTimeout(() => void connect(), 1500);
});
function write(data: string) {
  if (!s.vault.unlocked || state.value !== "connected") return;
  if (props.broadcast && props.included && props.broadcastIds.length > 1)
    void s.run(() => terminal.broadcast(props.broadcastIds, data));
  else if (handle) void s.run(() => handle!.write(data));
}
function fitNow() {
  if (!container.value?.clientWidth || !container.value?.clientHeight) return;
  fit.fit();
  if (handle && term && `${term.cols}:${term.rows}`!==lastSize){lastSize=`${term.cols}:${term.rows}`;void s.run(() => handle!.resize(term!.cols, term!.rows));}
}
async function connect() {
  if (!term || !s.vault.unlocked) return;
  clearTimeout(reconnectTimer);
  state.value = "connecting";
  try {
    exits.clear();
    if (handle) await handle.close();
    handle = undefined;
    exits.begin();
    exitCode.value = null;
    handle = props.pane.docker
      ? await terminal.openDocker(props.pane.docker.hostId, props.pane.docker.container, props.pane.docker.sudo, term.cols, term.rows, bytes => term?.write(bytes))
      : props.pane.hostId
      ? await terminal.openSsh(
          props.pane.hostId,
          term.cols,
          term.rows,
          (bytes) => term?.write(bytes),
        )
      : await terminal.openLocal(
          s.settings?.terminal.local_shell || null,
          term.cols,
          term.rows,
          (bytes) => term?.write(bytes),
        );
    if (disposed) {
      await handle.close();
      return;
    }
    if (!exits.attach(handle.session_id)) return;
    lastSize="";
    emit("session", handle.session_id);
    state.value = "connected";
    fitNow();
    term.focus();
    if (props.pane.hostId && !props.pane.docker) await forwards.autostart(props.pane.hostId);
  } catch (e) {
    exits.clear();
    if (!disposed) {
      state.value = "ended";
      s.error(e);
    }
  }
}
function pasteEvent(e: ClipboardEvent) {
  if (!s.settings?.terminal.confirm_multiline_paste || !s.vault.unlocked)
    return;
  const text = e.clipboardData?.getData("text") || "";
  if (/[\r\n]/.test(text)) {
    e.preventDefault();
    e.stopPropagation();
    paste.value = text;
  }
}
function find() {
  search.findNext(query.value);
}
watch(
  () => s.vault.unlocked,
  (unlocked) => {
    if (!unlocked) {
      paste.value = "";
      query.value = "";
      searching.value = false;
    }
  },
);
watch(
  () => s.settings?.terminal,
  () => {
    if (term) Object.assign(term.options, options());
    fitNow();
  },
  { deep: true },
);
onMounted(async () => {
  if (!container.value) return;
  translateTerminal();
  term = new Xterm({ ...options(), allowProposedApi: true });
  term.loadAddon(fit);
  term.loadAddon(search);
  term.loadAddon(
    new WebLinksAddon((_e, url) => {
      if (/^https?:\/\//i.test(url)) void s.run(() => openUrl(url));
    }),
  );
  term.loadAddon(new Unicode11Addon());
  term.unicode.activeVersion = "11";
  term.open(container.value);
  // Mock mode (browser tests) keeps the DOM renderer: its text is inspectable.
  if (!import.meta.env.VITE_KIITOS_MOCK && useWebglRenderer(navigator.userAgent)) try {
    const {WebglAddon}=await import("@xterm/addon-webgl");
    if(disposed)return;
    const gl = new WebglAddon();
    gl.onContextLoss(() => gl.dispose());
    term.loadAddon(gl);
  } catch {
    /* The built-in DOM renderer remains available. */
  }
  term.attachCustomKeyEventHandler((e) => {
    if (e.defaultPrevented) return false;
    if ((e.ctrlKey || e.metaKey) && e.shiftKey && e.key.toLowerCase() === "f") {
      if (e.type === "keydown") searching.value = !searching.value;
      return false;
    }
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") return false;
    return s.vault.unlocked;
  });
  term.onData(write);
  term.onSelectionChange(() => {
    if (
      s.settings?.terminal.copy_on_select &&
      s.vault.unlocked &&
      term?.hasSelection()
    )
      void s.run(() => copyText(term!.getSelection()));
  });
  container.value.addEventListener("paste", pasteEvent, true);
  observer = new ResizeObserver(()=>{cancelAnimationFrame(resizeFrame);resizeFrame=requestAnimationFrame(fitNow)});
  observer.observe(container.value);
  fitNow();
  unlisten = await events.onTerminalExit(exits.receive);
  await connect();
});
onBeforeUnmount(() => {
  disposed = true;
  exits.clear();
  clearTimeout(reconnectTimer);
  unlisten?.();
  observer?.disconnect();
  cancelAnimationFrame(resizeFrame);
  container.value?.removeEventListener("paste", pasteEvent, true);
  if (handle) void s.run(() => handle!.close());
  term?.dispose();
  paste.value = "";
});
</script>
<template>
  <section
    class="terminal-pane"
    :class="{ broadcast: included && broadcast }"
    :aria-label="t('terminal.pane', { name: pane.title })"
  >
    <header class="pane-header">
      <label v-if="broadcast" class="check"
        ><input
          type="checkbox"
          :checked="included"
          :aria-label="`${t('terminal.include')} ${pane.title}`"
          @change="emit('toggle')" /></label
      ><Terminal :size="15" /><strong>{{ pane.title }}</strong
      ><small>{{ t(pane.docker ? "docker.shellType" : pane.hostId ? "terminal.ssh" : "terminal.local") }}</small
      ><Radio
        v-if="included && broadcast"
        class="accent-text"
        :size="16"
      /><span class="grow" /><button
        class="plain"
        :aria-label="t('terminal.search')"
        @click="searching = !searching"
      >
        <Search :size="15" />
</button
      ><button
        class="plain"
        :aria-label="t('terminal.closePane')"
        @click="emit('close')"
      >
        <X :size="16" />
      </button>
    </header>
    <form v-if="searching" class="terminal-search" @submit.prevent="find">
      <input
        v-model="query"
        autofocus
        :aria-label="t('terminal.search')"
        :placeholder="t('terminal.search')"
      /><UiButton type="submit" :label="t('terminal.find')" /><button
        type="button"
        class="plain"
        :aria-label="t('app.close')"
        @click="searching = false"
      >
        <X :size="16" />
      </button>
    </form>
    <div
      ref="container"
      class="xterm-container"
      :aria-label="t('terminal.pane', { name: pane.title })"
    />
    <div v-if="state !== 'connected'" class="terminal-state">
      <span>{{
        state === "connecting"
          ? t("terminal.connecting")
          : t("terminal.exit", { code: exitCode ?? "—" })
      }}</span
      ><UiButton
        v-if="state === 'ended'"
        :label="t('terminal.reconnect')"
        @click="connect"
      />
    </div>
    <Modal
      v-if="paste && s.vault.unlocked"
      :title="t('terminal.pasteTitle')"
      @close="paste = ''"
      >
<p>{{ t("terminal.pasteWarning") }}</p>
      <pre class="paste-preview">{{ paste }}</pre>
      <template #footer
        >
<UiButton :label="t('app.cancel')" @click="paste = ''" /><UiButton
          primary
          :label="t('terminal.paste')"
          @click="
            write(paste.replace(/\r?\n/g, '\r'));
            paste = '';
          " />
</template
    >
</Modal>
  </section>
</template>
