<script setup lang="ts">
import { useI18n } from "vue-i18n";
const { t } = useI18n();
import horizontalLight from "../assets/brand/kiitos-horizontal-claro.svg?no-inline";
import horizontalDark from "../assets/brand/kiitos-horizontal-oscuro.svg?no-inline";
import symbol from "../assets/brand/kiitos-isotipo.svg?no-inline";
import smallSymbol from "../assets/brand/kiitos-isotipo-pequeno.svg?no-inline";

withDefaults(defineProps<{
  variant?: "horizontal" | "symbol" | "small-symbol";
  decorative?: boolean;
}>(), { variant: "horizontal", decorative: false });
</script>

<template>
  <span class="brand-logo" :class="`brand-logo--${variant}`">
    <template v-if="variant === 'horizontal'">
      <img class="brand-logo-light" :src="horizontalLight" :alt="decorative ? '' : t('app.brand')" width="1500" height="460" />
      <img class="brand-logo-dark" :src="horizontalDark" :alt="decorative ? '' : t('app.brand')" width="1500" height="460" />
    </template>
    <img v-else :src="variant === 'small-symbol' ? smallSymbol : symbol" :alt="decorative ? '' : t('app.brand')" width="512" height="512" />
  </span>
</template>

<style>
.brand-logo {
  display: inline-flex;
  flex: 0 0 auto;
  vertical-align: middle;
}
.brand-logo--horizontal { width: 192px; }
.brand-logo--symbol { width: 56px; }
.brand-logo--small-symbol { width: 28px; }
.brand-logo img { display: block; width: 100%; height: auto; }
/* CSS follows the app class in the same paint, including settings previews. */
.brand-logo .brand-logo-dark { display: none; }
.dark .brand-logo .brand-logo-light { display: none; }
.dark .brand-logo .brand-logo-dark { display: block; }
</style>
