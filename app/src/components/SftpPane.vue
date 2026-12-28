<script setup lang="ts">
import { compareText } from '../utils/locale';
import { ref, computed, watch } from 'vue';
import { useI18n } from 'vue-i18n';
import { Folder, File, Link, ChevronLeft, ChevronRight, ArrowUp, RefreshCw, FolderPlus, Star, Pencil, Trash2, Shield, Copy } from 'lucide-vue-next';
import { isTextFile } from '../utils/editor';
import { sftp } from '../api';
import type { Entry, Bookmark } from '../bindings';
import { useWorkspace } from '../stores/workspace';
import { formatBytes, formatDate, modeToRwx, parseOctal } from '../utils/operations';
import { splitEndpointPath, endpointBreadcrumbs, joinEndpointPath, parentEndpointPath, isAbsoluteEndpointPath } from '../utils/paths';
import { copyText } from '../utils/ui';
import Modal from './Modal.vue';
import UiButton from './UiButton.vue';
const props = defineProps<{
    initial: string;
    label: string;
    hidden: boolean;
}>();
const emit = defineEmits<{
    transfer: [
        source: {
            endpoint: string;
            paths: string[];
        },
        destination: {
            endpoint: string;
            path: string;
        }
    ];
}>();
const s = useWorkspace(), { t } = useI18n(), endpoint = ref(props.initial), path = ref(''), pathInput = ref(''), entries = ref<Entry[]>([]), selected = ref<string[]>([]), bookmarks = ref<Bookmark[]>([]);
const trail = ref<string[]>([]), position = ref(-1), busy = ref(false), failed = ref(false), sort = ref<'name' | 'mode' | 'size' | 'mtime'>('name'), ascending = ref(true);
const dialog = ref<'' | 'mkdir' | 'rename' | 'delete' | 'chmod' | 'bookmark'>(''), name = ref(''), mode = ref('644'), saving = ref(false), dragOver = ref(false);
let generation = 0;
const chosen = computed(() => entries.value.filter(e => selected.value.includes(e.path)));
const visible = computed(() => entries.value.filter(e => props.hidden || !e.hidden).sort((a, b) => {
    if (a.kind === 'dir' && b.kind !== 'dir')
        return -1;
    if (b.kind === 'dir' && a.kind !== 'dir')
        return 1;
    const value = sort.value === 'name' ? compareText(a.name, b.name) : Number(a[sort.value] ?? 0) - Number(b[sort.value] ?? 0);
    return value * (ascending.value ? 1 : -1);
}));
const parsedPath = computed(() => splitEndpointPath(endpoint.value, path.value, s.info?.os));
const crumbs = computed(() => endpointBreadcrumbs(endpoint.value, path.value, s.info?.os));
async function load(next = path.value, record = true) {
    if (!s.vault.unlocked)
        return;
    if (!isAbsoluteEndpointPath(endpoint.value, next, s.info?.os)) {
        s.notify(t('sftp.absolutePathRequired'), undefined, true);
        pathInput.value = path.value;
        return;
    }
    const ticket = ++generation;
    busy.value = true;
    failed.value = false;
    try {
        const [list, marks] = await Promise.all([sftp.list(endpoint.value, next), sftp.bookmarks(endpoint.value)]);
        if (ticket !== generation)
            return;
        entries.value = list;
        bookmarks.value = marks;
        path.value = next;
        pathInput.value = next;
        selected.value = [];
        if (record && trail.value[position.value] !== next) {
            trail.value = trail.value.slice(0, position.value + 1);
            trail.value.push(next);
            position.value = trail.value.length - 1;
        }
    }
    catch (e) {
        if (ticket === generation) {
            failed.value = true;
            s.error(e);
        }
    }
    finally {
        if (ticket === generation)
            busy.value = false;
    }
}
async function home() { const ticket = ++generation; entries.value = []; selected.value = []; trail.value = []; position.value = -1; busy.value = true; try {
    const home = await sftp.home(endpoint.value);
    if (ticket === generation)
        await load(home);
}
catch (e) {
    s.error(e);
    busy.value = false;
    failed.value = true;
} }
watch(endpoint, home, { immediate: true });
watch(() => props.initial, value => { endpoint.value = value; });
function goHistory(offset: number) { const next = position.value + offset; if (next < 0 || next >= trail.value.length)
    return; position.value = next; void load(trail.value[next], false); }
function toggle(entry: Entry) { selected.value = selected.value.includes(entry.path) ? selected.value.filter(p => p !== entry.path) : [...selected.value, entry.path]; }
function changeSort(column: typeof sort.value) { if (sort.value === column)
    ascending.value = !ascending.value;
else {
    sort.value = column;
    ascending.value = true;
} }
function open(kind: typeof dialog.value) { dialog.value = kind; name.value = kind === 'rename' ? chosen.value[0]?.name || '' : kind === 'bookmark' ? crumbs.value[crumbs.value.length - 1]?.name || parsedPath.value.root : ''; mode.value = (chosen.value[0]?.mode ?? 0o644).toString(8).slice(-4); }
const join = (dir: string, leaf: string) => joinEndpointPath(endpoint.value, dir, leaf, s.info?.os);
async function submit() {
    if (!dialog.value || saving.value)
        return;
    if (['mkdir', 'rename'].includes(dialog.value) && (!name.value.trim() || name.value.includes('/') || (parsedPath.value.separator === '\\' && name.value.includes('\\')) || ['.', '..'].includes(name.value))) {
        s.notify(t('sftp.invalidName'), undefined, true);
        return;
    }
    saving.value = true;
    try {
        if (dialog.value === 'mkdir')
            await sftp.mkdir(endpoint.value, join(path.value, name.value.trim()));
        if (dialog.value === 'rename' && chosen.value[0])
            await sftp.rename(endpoint.value, chosen.value[0].path, join(path.value, name.value.trim()));
        if (dialog.value === 'delete')
            await sftp.remove(endpoint.value, selected.value);
        if (dialog.value === 'chmod') {
            const value = parseOctal(mode.value);
            if (value == null)
                return;
            await Promise.all(selected.value.map(file => sftp.chmod(endpoint.value, file, value)));
        }
        if (dialog.value === 'bookmark')
            await sftp.addBookmark(endpoint.value, path.value, name.value.trim());
        dialog.value = '';
        await load();
    }
    catch (e) {
        s.error(e);
    }
    finally {
        saving.value = false;
    }
}
function bit(shift: number, on: boolean) { const value = parseOctal(mode.value) ?? 0; mode.value = (on ? value | (1 << shift) : value & ~(1 << shift)).toString(8).padStart(3, '0'); }
function drag(e: DragEvent, entry: Entry) { const paths = selected.value.includes(entry.path) ? selected.value : [entry.path]; e.dataTransfer?.setData('application/x-kiitos-sftp', JSON.stringify({ endpoint: endpoint.value, paths })); if (e.dataTransfer)
    e.dataTransfer.effectAllowed = 'copy'; }
function drop(e: DragEvent) { dragOver.value = false; const data = e.dataTransfer?.getData('application/x-kiitos-sftp'); if (!data)
    return; try {
    const source = JSON.parse(data) as {
        endpoint: string;
        paths: string[];
    };
    if (typeof source.endpoint === 'string' && Array.isArray(source.paths) && source.paths.every(p => typeof p === 'string'))
        emit('transfer', source, { endpoint: endpoint.value, path: path.value });
}
catch { /* Ignore unrelated drag data. */ } }
async function deleteBookmark(id: string) { await s.run(async () => { await sftp.removeBookmark(id); bookmarks.value = await sftp.bookmarks(endpoint.value); }); }
defineExpose({ endpoint, path, selected, reload: load });
</script>
<template>
  <section class="sftp-pane card" :aria-label="label" :class="{'drop-target':dragOver}" @dragover.prevent="dragOver=true" @dragleave="dragOver=false" @drop.prevent="drop">
    <header class="sftp-pane-heading">
      <Folder :size="20" />
      <label class="field grow">
        <span class="sr-only">{{ label }}</span>
        <span class="select-control"><select v-model="endpoint">
          <option value="local">{{ t('sftp.local') }}</option>
          <option v-for="host in s.hosts" :key="host.id" :value="host.id">{{ host.name }}</option>
        </select></span>
      </label>
      <button class="plain" :aria-label="t('sftp.addBookmark')" @click="open('bookmark')">
        <Star :size="18" />
      </button>
    </header>
    <div class="sftp-navigation">
      <button class="plain" :disabled="position<1 || busy" :aria-label="t('app.back')" @click="goHistory(-1)">
        <ChevronLeft :size="17" />
      </button>
      <button class="plain" :disabled="position>=trail.length-1 || busy" :aria-label="t('sftp.forward')" @click="goHistory(1)">
        <ChevronRight :size="17" />
      </button>
      <button class="plain" :disabled="!parsedPath.segments.length || busy" :aria-label="t('sftp.up')" @click="load(parentEndpointPath(endpoint,path,s.info?.os))">
        <ArrowUp :size="17" />
      </button>
      <form class="grow" @submit.prevent="load(pathInput)">
        <input v-model="pathInput" class="mono" :aria-label="t('sftp.path')" />
      </form>
      <button class="plain" :aria-label="t('app.refresh')" :disabled="busy" @click="load()">
        <RefreshCw :size="17" />
      </button>
      <button class="plain" :aria-label="t('sftp.newFolder')" @click="open('mkdir')">
        <FolderPlus :size="18" />
      </button>
    </div>
    <nav class="breadcrumbs" :aria-label="t('sftp.breadcrumb')">
      <button @click="load(parsedPath.root)">{{ parsedPath.root }}</button>
      <template v-for="(crumb, index) in crumbs" :key="crumb.path">
        <span v-if="index > 0 || !parsedPath.root.endsWith(parsedPath.separator)">{{ parsedPath.separator }}</span>
        <button @click="load(crumb.path)">{{ crumb.name }}</button>
      </template>
    </nav>
    <div v-if="bookmarks.length" class="sftp-bookmarks">
      <span v-for="mark in bookmarks" :key="mark.id">
        <button class="plain text-link" @click="load(mark.path)">
          <Star :size="12" />
          {{ mark.name }}
        </button>
        <button class="plain" :aria-label="`${t('app.remove')} ${mark.name}`" @click="deleteBookmark(mark.id)">×</button>
      </span>
    </div>
    <div class="sftp-files table-frame" :aria-busy="busy">
      <table>
        <thead>
          <tr>
            <th>
              <input type="checkbox" :checked="!!visible.length && visible.every(e=>selected.includes(e.path))" :aria-label="t('sftp.selectAll')" @change="selected=($event.target as HTMLInputElement).checked?visible.map(e=>e.path):[]" />
            </th>
            <th v-for="column in ['name','mode','size','mtime'] as const" :key="column" :aria-sort="sort===column?(ascending?'ascending':'descending'):'none'">
              <button class="plain" @click="changeSort(column)">
                {{ t(`sftp.${column}`) }}
                <span v-if="sort===column">{{ ascending?'↑':'↓' }}</span>
              </button>
            </th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="entry in visible" :key="entry.path" :class="{selected:selected.includes(entry.path)}" draggable="true" @dragstart="drag($event,entry)">
            <td>
              <input type="checkbox" :aria-label="`${t('app.select')} ${entry.name}`" :checked="selected.includes(entry.path)" @change="toggle(entry)" />
            </td>
            <td>
              <button class="plain sftp-filename" @dblclick="entry.kind !== 'dir' && !entry.target_is_dir && isTextFile(entry.path) && s.openEditor(endpoint, entry.path)" @click="entry.kind==='dir'||entry.target_is_dir?load(join(path,entry.name)):toggle(entry)">
                <Folder v-if="entry.kind==='dir'" class="folder-icon" :size="17" />
                <Link v-else-if="entry.kind==='symlink'" :size="17" />
                <File v-else :size="17" />
                <span>{{ entry.name }}</span>
              </button>
            </td>
            <td class="mono" :title="entry.mode?.toString(8)">{{ modeToRwx(entry.mode) }}</td>
            <td>{{ entry.kind==='dir'?'—':formatBytes(entry.size) }}</td>
            <td class="muted">{{ formatDate(entry.mtime==null?null:entry.mtime*1000) }}</td>
          </tr>
        </tbody>
      </table>
      <p v-if="!visible.length" class="empty-inline">{{ t(busy?'app.loading':failed?'app.error':'sftp.empty') }}</p>
      <UiButton v-if="failed" :label="t('app.retry')" @click="load()" />
    </div>
    <footer class="sftp-actions">
      <small class="muted">{{ t('sftp.selected',{count:selected.length}) }}</small>
      <span class="grow" />
      <UiButton :label="t('editor.edit')" :disabled="chosen.length !== 1 || chosen[0]?.kind === 'dir' || chosen[0]?.target_is_dir" @click="chosen[0] && s.openEditor(endpoint, chosen[0].path)" />
      <button class="plain" :disabled="chosen.length!==1" :aria-label="t('sftp.rename')" @click="open('rename')">
        <Pencil :size="16" />
      </button>
      <button class="plain" :disabled="!chosen.length" :aria-label="t('sftp.chmod')" @click="open('chmod')">
        <Shield :size="16" />
      </button>
      <button class="plain" :disabled="chosen.length!==1" :aria-label="t('sftp.copyPath')" @click="s.run(()=>copyText(chosen[0]!.path))">
        <Copy :size="16" />
      </button>
      <button class="plain danger-text" :disabled="!chosen.length" :aria-label="t('app.delete')" @click="open('delete')">
        <Trash2 :size="16" />
      </button>
    </footer>
    <Modal v-if="dialog" :title="t(`sftp.${dialog==='mkdir'?'newFolder':dialog==='bookmark'?'addBookmark':dialog}`)" @close="!saving && (dialog='')">
      <form id="sftp-operation" class="stack" @submit.prevent="submit">
        <template v-if="dialog==='delete'">
          <p>{{ t('app.deleteWarning') }}</p>
          <ul>
            <li v-for="entry in chosen" :key="entry.path">{{ entry.name }}</li>
          </ul>
        </template>
        <template v-else-if="dialog==='chmod'">
          <label class="field">
            <span>{{ t('sftp.octal') }}</span>
            <input v-model="mode" class="mono" pattern="[0-7]{3,4}" required maxlength="4" />
          </label>
          <p class="mono">{{ modeToRwx(parseOctal(mode)) }}</p>
          <div class="permission-grid">
            <div v-for="(owner,i) in ['owner','group','others']" :key="owner">
              <strong>{{ t(`sftp.${owner}`) }}</strong>
              <label v-for="(permission,j) in ['read','write','execute']" :key="permission" class="check">
                <input type="checkbox" :checked="!!((parseOctal(mode)||0)&(1<<(8-i*3-j)))" @change="bit(8-i*3-j,($event.target as HTMLInputElement).checked)" />
                {{ t(`sftp.${permission}`) }}
              </label>
            </div>
          </div>
        </template>
        <label v-else class="field">
          <span>{{ t('app.name') }}</span>
          <input v-model="name" required autofocus />
        </label>
      </form>
      <template #footer>
        <UiButton :label="t('app.cancel')" :disabled="saving" @click="dialog=''" />
        <UiButton :primary="dialog!=='delete'" :danger="dialog==='delete'" :label="t(dialog==='delete'?'app.delete':dialog==='mkdir'?'app.create':dialog==='bookmark'?'app.add':'app.save')" type="submit" form="sftp-operation" :loading="saving" />
      </template>
    </Modal>
  </section>
</template>
