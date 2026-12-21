<script setup lang="ts">
import {computed} from 'vue'
import {Monitor} from 'lucide-vue-next'
import {osIcons} from '../theme/os-icons'
const props=defineProps<{hint:string|null}>()
const path=computed(()=>{const name=props.hint?.toLowerCase().replace(/[^a-z]/g,'');return osIcons[name as keyof typeof osIcons]})
</script>
<template><svg v-if="path" viewBox="0 0 24 24" width="23" height="23" fill="currentColor" aria-hidden="true" focusable="false"><path :d="path" /></svg><Monitor v-else :size="22" aria-hidden="true" /></template>
