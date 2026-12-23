<script setup lang="ts">
import { useI18n } from "vue-i18n";
export interface Field {
  key: string;
  label: string;
  kind?: "text" | "number" | "password" | "checkbox" | "select" | "textarea";
  required?: boolean;
  min?: number;
  max?: number;
  hint?: string;
  options?: { value: string; label: string }[];
  wide?: boolean;
}
const props = defineProps<{
    fields: Field[];
    model: Record<string, unknown>;
  }>(),
  { t } = useI18n();
function update(field: Field, e: Event) {
  const input = e.target as HTMLInputElement;
  props.model[field.key] =
    field.kind === "checkbox"
      ? input.checked
      : field.kind === "number"
        ? input.value === ""
          ? null
          : Number(input.value)
        : input.value;
}
</script>
<template>
  <div class="form-grid">
    <label
      v-for="field in fields"
      :key="field.key"
      :class="['field', { full: field.wide, check: field.kind === 'checkbox' }]"
      ><input
        v-if="field.kind === 'checkbox'"
        type="checkbox"
        :aria-label="t(field.label)"
        :checked="!!model[field.key]"
        @change="update(field, $event)"
      /><span>{{ t(field.label) }}</span
      ><span class="select-control"
        v-if="field.kind === 'select'"><select
        :aria-label="t(field.label)"
        :value="model[field.key] ?? ''"
        :required="field.required"
        @change="update(field, $event)"
      >
        <option v-for="o in field.options" :key="o.value" :value="o.value">
          {{ o.label }}
        </option></select
      ></span><textarea
        v-else-if="field.kind === 'textarea'"
        :aria-label="t(field.label)"
        :value="String(model[field.key] ?? '')"
        :required="field.required"
        rows="3"
        @input="update(field, $event)"
      /><input
        v-else-if="field.kind !== 'checkbox'"
        :type="field.kind || 'text'"
        :aria-label="t(field.label)"
        :value="model[field.key] ?? ''"
        :required="field.required"
        :min="field.min"
        :max="field.max"
        :autocomplete="field.kind === 'password' ? 'new-password' : 'off'"
        @input="update(field, $event)"
      /><small v-if="field.hint">{{ t(field.hint) }}</small></label
    >
  </div>
</template>
