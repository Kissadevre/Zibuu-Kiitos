<script setup lang="ts">
import { formatDateTime } from '../utils/locale';
import { computed } from "vue";
import { useI18n } from "vue-i18n";
import { AlertTriangle, ShieldCheck, LoaderCircle } from "lucide-vue-next";
import { useBackup } from "../stores/backup";
import Modal from "./Modal.vue";
import UiButton from "./UiButton.vue";
const b = useBackup(), { t, te } = useI18n();
const title = computed(() => t(`backup.${({ create: "create", password: "restore", preview: "preview", confirm: "replace", report: "merged", restarting: "restarting", closed: "restore" })[b.phase]}`));
const tableName = (id: string) => te(`backup.tables.${id}`) ? t(`backup.tables.${id}`) : t("backup.otherSection");
const date = computed(() => b.preview ? formatDateTime(new Date(b.preview.info.created_at), { dateStyle: "long", timeStyle: "short" }) : "");
</script>
<template>
  <Modal v-if="b.phase !== 'closed'" :title="title" :wide="b.phase === 'preview' || b.phase === 'report'" :blocking="b.busy || b.phase === 'restarting'" @close="b.cancel">
    <div class="backup-dialog stack" :aria-busy="b.busy">
      <form v-if="b.phase === 'create' || b.phase === 'password'" id="backup-password" class="stack" @submit.prevent="b.phase === 'create' ? b.save() : b.unlock()">
        <p v-if="b.phase === 'password'" class="mono break">{{ b.file }}</p>
        <p v-else class="muted">{{ t('backup.passwordHint') }}</p>
        <label class="field"><span>{{ t('backup.password') }}</span><input v-model="b.password" type="password" required :minlength="b.phase === 'create' ? 12 : undefined" :autocomplete="b.phase === 'create' ? 'new-password' : 'off'" :disabled="b.busy" autofocus /></label>
        <template v-if="b.phase === 'create'">
          <div class="strength" role="meter" :aria-label="t('vault.strength')" aria-valuemin="0" aria-valuemax="3" :aria-valuenow="b.strength" :aria-valuetext="t(b.strength ? `vault.${['weak', 'medium', 'strong'][b.strength - 1]}` : 'backup.minimum')"><span v-for="i in 3" :key="i" :class="{ filled: b.strength >= i }" /></div>
          <small class="muted"><template v-if="b.strength">{{ t(`vault.${['weak', 'medium', 'strong'][b.strength - 1]}`) }} · </template>{{ t('backup.minimum') }}</small>
          <label class="field"><span>{{ t('backup.confirmPassword') }}</span><input v-model="b.repeat" type="password" required minlength="12" autocomplete="new-password" :disabled="b.busy" /></label>
          <div class="callout warning"><AlertTriangle :size="20" /><span>{{ t('backup.warning') }}</span></div>
        </template>
      </form>
      <template v-else-if="b.phase === 'preview' && b.preview">
        <dl class="backup-info"><dt>{{ t('backup.date') }}</dt><dd>{{ date }}</dd><dt>{{ t('app.version') }}</dt><dd>{{ b.preview.info.app_version }}</dd></dl>
        <div class="table-scroll"><table class="backup-counts"><caption class="sr-only">{{ t('backup.contents') }}</caption><thead><tr><th scope="col">{{ t('backup.section') }}</th><th scope="col">{{ t('backup.inBackup') }}</th><th v-if="!b.fresh" scope="col">{{ t('backup.toAdd') }}</th></tr></thead><tbody><tr v-for="row in b.preview.tables" :key="row.table"><th scope="row">{{ tableName(row.table) }}</th><td>{{ row.in_backup }}</td><td v-if="!b.fresh">{{ row.new }}</td></tr></tbody></table></div>
        <fieldset class="backup-modes" :disabled="b.busy">
          <legend>{{ t('backup.mode') }}</legend>
          <label v-if="!b.fresh" class="backup-mode"><input v-model="b.mode" type="radio" name="restore-mode" value="merge" /><span><strong>{{ t('backup.merge') }}</strong><small>{{ t('backup.mergeHint') }}</small></span></label>
          <label class="backup-mode"><input v-model="b.mode" type="radio" name="restore-mode" value="replace" /><span><strong>{{ t('backup.replace') }}</strong><small>{{ t(b.fresh ? 'backup.freshHint' : 'backup.replaceHint') }}</small></span></label>
        </fieldset>
        <div v-if="b.mode === 'merge' && b.preview.duplicate_hosts.length" class="callout warning"><AlertTriangle :size="20" /><span>{{ t('backup.duplicates', { names: b.preview.duplicate_hosts.join(', ') }) }}</span></div>
      </template>
      <form v-else-if="b.phase === 'confirm'" id="backup-confirm" class="stack" @submit.prevent="b.restore">
        <div class="callout warning"><AlertTriangle :size="20" /><span>{{ t(b.fresh ? 'backup.freshHint' : 'backup.replaceHint') }}</span></div>
        <label class="field"><span>{{ t(b.fresh ? 'backup.newMaster' : 'backup.currentMaster') }}</span><input v-model="b.master" type="password" required :minlength="b.fresh ? 8 : undefined" :autocomplete="b.fresh ? 'new-password' : 'current-password'" :disabled="b.busy" autofocus /></label>
        <template v-if="b.fresh"><small class="muted">{{ t('vault.minimum') }}</small><label class="field"><span>{{ t('backup.confirmMaster') }}</span><input v-model="b.masterRepeat" type="password" required minlength="8" autocomplete="new-password" :disabled="b.busy" /></label></template>
      </form>
      <template v-else-if="b.phase === 'report' && b.report">
        <p class="success-text backup-success"><ShieldCheck :size="20" />{{ t('backup.mergeSuccess') }}</p>
        <div class="table-scroll"><table class="backup-counts"><caption class="sr-only">{{ t('backup.merged') }}</caption><thead><tr><th scope="col">{{ t('backup.section') }}</th><th scope="col">{{ t('backup.added') }}</th></tr></thead><tbody><tr v-for="row in b.report.added" :key="row.table"><th scope="row">{{ tableName(row.table) }}</th><td>{{ row.new }}</td></tr></tbody></table></div>
        <p class="muted">{{ t('backup.dropped', { count: b.report.dropped }) }}</p>
      </template>
      <p v-else-if="b.phase === 'restarting'" class="backup-success" role="status"><LoaderCircle class="backup-spinner" :size="24" />{{ t('backup.restartHint') }}</p>
      <p v-if="b.validation" role="alert" class="danger-text">{{ b.validation }}</p>
    </div>
    <template v-if="b.phase !== 'restarting'" #footer>
      <UiButton :label="t(b.phase === 'report' ? 'app.close' : 'app.cancel')" :disabled="b.busy" @click="b.cancel" />
      <UiButton v-if="b.phase === 'confirm'" :label="t('app.back')" :disabled="b.busy" @click="b.back" />
      <UiButton v-if="b.phase === 'create' || b.phase === 'password'" primary :label="t(b.phase === 'create' ? 'backup.create' : 'backup.showPreview')" type="submit" form="backup-password" :loading="b.busy" />
      <UiButton v-else-if="b.phase === 'preview'" primary :label="t(b.mode === 'merge' ? 'backup.merge' : 'app.continue')" :loading="b.busy" @click="b.choose" />
      <UiButton v-else-if="b.phase === 'confirm'" primary :label="t('backup.replaceConfirm')" type="submit" form="backup-confirm" :loading="b.busy" />
      <UiButton v-else-if="b.phase === 'report' && b.validation" :label="t('app.retry')" @click="b.reload" />
    </template>
  </Modal>
</template>
