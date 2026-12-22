<script setup lang="ts">
import { useI18n } from 'vue-i18n';
import type { Variable } from '../bindings';
import UiButton from './UiButton.vue';
const variables = defineModel<Variable[]>({ required: true }), { t } = useI18n();
</script>
<template>
  <fieldset class="variables-editor">
    <legend>{{ t('automations.variables') }}</legend>
    <div v-for="(variable,i) in variables" :key="i" class="variable-row">
      <label class="field">
        <span>{{ t('automations.variableName') }}</span>
        <input v-model="variable.name" pattern="[A-Za-z_][A-Za-z0-9_]*" required />
      </label>
      <label class="field">
        <span>{{ t('automations.defaultValue') }}</span>
        <input v-model="variable.default" />
      </label>
      <label class="check">
        <input v-model="variable.prompt" type="checkbox" />
        {{ t('automations.prompt') }}
      </label>
      <UiButton :label="t('app.remove')" @click="variables.splice(i,1)" />
    </div>
    <UiButton :label="t('automations.addVariable')" @click="variables.push({name:'',default:'',prompt:true})" />
  </fieldset>
</template>
