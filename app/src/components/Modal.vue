<script setup lang="ts">
import Dialog from "primevue/dialog";
import {useI18n} from "vue-i18n";
const {t}=useI18n();
defineProps<{ title: string; wide?: boolean; blocking?: boolean }>();
const emit = defineEmits<{ close: [] }>();
</script>
<template>
  <Dialog
    :visible="true"
    modal
    :header="title"
    :style="{ width: wide ? '760px' : '520px', maxWidth: '94vw' }"
    :closeButtonProps="{ severity: 'secondary', variant: 'text', rounded: true, 'aria-label': t('app.close') }"
    :draggable="false"
    :closable="!blocking"
    :closeOnEscape="!blocking"
    :dismissableMask="false"
    @update:visible="emit('close')"
    >
<slot /><template v-if="$slots.footer" #footer
      >
<slot name="footer" />
</template
  >
</Dialog>
</template>
