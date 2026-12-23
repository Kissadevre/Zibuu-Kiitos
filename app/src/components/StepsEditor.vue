<script setup lang="ts">
import { ref } from 'vue';
import { useI18n } from 'vue-i18n';
import { GripVertical, ArrowUp, ArrowDown, Trash2, Plus } from 'lucide-vue-next';
import type { Step } from '../bindings';
import FieldGrid, { type Field } from './FieldGrid.vue';
import UiButton from './UiButton.vue';
const steps = defineModel<Step[]>({ required: true }), { t } = useI18n(), dragIndex = ref(-1), kind = ref('run');
const kinds = ['run', 'script', 'upload', 'download', 'wait', 'condition'];
const defaults: Record<string, Record<string, unknown>> = { run: { command: '' }, script: { script: '', shell: 'bash' }, upload: { local_path: '', remote_path: '' }, download: { remote_path: '', local_dir: '' }, wait: { seconds: 5 }, condition: { on: 'exit_code', equals: '0', contains: '', else: 'stop' } };
function field(key: string, kind: Field['kind'] = 'text', required = true): Field { return { key, label: `automations.${key}`, kind, required }; }
function fields(step: Step): Field[] { switch (step.kind) {
    case 'run': return [field('command', 'textarea')];
    case 'script': return [field('script', 'textarea'), { ...field('shell', 'select'), options: ['bash', 'sh'].map(value => ({ value, label: value })) }];
    case 'upload': return [field('local_path'), field('remote_path')];
    case 'download': return [field('remote_path'), field('local_dir')];
    case 'wait': return [{ ...field('seconds', 'number'), min: 0 }];
    default: return [{ ...field('on', 'select'), options: ['exit_code', 'output'].map(value => ({ value, label: t(`automations.${value}`) })) }, step.config.on === 'output' ? field('contains') : field('equals'), { ...field('else', 'select'), options: ['stop', 'skip_next', 'continue'].map(value => ({ value, label: t(`automations.${value}`) })) }];
} }
function add() { steps.value.push({ kind: kind.value, config: { ...defaults[kind.value] } }); }
function reorder(from: number, to: number) { if (from < 0 || to < 0 || to >= steps.value.length || from === to)
    return; const [step] = steps.value.splice(from, 1); steps.value.splice(to, 0, step); dragIndex.value = -1; }
</script>
<template>
  <section class="steps-editor">
    <h2>{{ t('automations.steps') }}</h2>
    <p class="muted">{{ t('automations.stepsHint') }}</p>
    <article v-for="(step,i) in steps" :key="i" class="automation-step" draggable="true" @dragstart.self="dragIndex=i" @dragover.prevent @drop.prevent="reorder(dragIndex,i)">
      <div class="step-order" draggable="true" @dragstart="dragIndex=i">
        <GripVertical :size="17" />
        <strong>{{ i+1 }}</strong>
      </div>
      <div class="step-content">
        <header class="section-heading">
          <label class="field">
            <span class="sr-only">{{ t('automations.stepKind',{count:i+1}) }}</span>
            <span class="select-control"><select v-model="step.kind" @change="step.config={...defaults[step.kind]}">
              <option v-for="value in kinds" :key="value" :value="value">{{ t(`automations.kind_${value}`) }}</option>
            </select></span>
          </label>
          <div class="actions">
            <button type="button" class="plain" :disabled="i===0" :aria-label="t('automations.moveUp',{count:i+1})" @click="reorder(i,i-1)">
              <ArrowUp :size="15" />
            </button>
            <button type="button" class="plain" :disabled="i===steps.length-1" :aria-label="t('automations.moveDown',{count:i+1})" @click="reorder(i,i+1)">
              <ArrowDown :size="15" />
            </button>
            <button type="button" class="plain danger-text" :aria-label="t('automations.removeStep',{count:i+1})" @click="steps.splice(i,1)">
              <Trash2 :size="15" />
            </button>
          </div>
        </header>
        <FieldGrid :fields="fields(step)" :model="step.config" />
      </div>
    </article>
    <div class="actions mt">
      <span class="select-control"><select v-model="kind" :aria-label="t('automations.newStepKind')">
        <option v-for="value in kinds" :key="value" :value="value">{{ t(`automations.kind_${value}`) }}</option>
      </select></span>
      <UiButton :label="t('automations.addStep')" @click="add">
        <Plus :size="16" />
        {{ t('automations.addStep') }}
      </UiButton>
    </div>
  </section>
</template>
