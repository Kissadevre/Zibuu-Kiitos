<script setup lang="ts">
import { onMounted, onBeforeUnmount, ref, watch } from 'vue';
import { formatDateTime, formatNumber, formatChartTime } from '../utils/locale';
import { useI18n } from 'vue-i18n';
import type { ECharts } from 'echarts/core';
const props = defineProps<{
    points: [
        number,
        number | null
    ][];
    label: string;
    unit?: string;
    /** Fixed top of the axis, such as 100 for percentages. */
    max?: number;
    /** Values on the axis and in the tooltip; plain numbers by default. */
    format?: (value: number) => string;
    gaps?: [
        number,
        number
    ][];
    range?: [
        number,
        number
    ];
}>();
const el = ref<HTMLElement>();
const { t, locale } = useI18n(), loading = ref(true), failed = ref(false);
let disposed = false;
let chart: ECharts | undefined, resize: ResizeObserver | undefined, appearance: MutationObserver | undefined;
const show = (value: number) => (props.format ?? formatNumber)(value);
function draw() {
    if (!el.value || !chart)
        return;
    const css = getComputedStyle(el.value), color = (name: string) => css.getPropertyValue(name).trim();
    const span = (props.range?.[1] ?? props.points[props.points.length - 1]?.[0] ?? 0) - (props.range?.[0] ?? props.points[0]?.[0] ?? 0);
    chart.setOption({ animation: false, aria: { enabled: true, label: { description: props.label } }, textStyle: { fontFamily: css.fontFamily, color: color('--muted') }, grid: { left: props.format ? 72 : 48, right: 16, top: 20, bottom: 32 }, tooltip: { trigger: 'axis', renderMode: 'richText', formatter: (params: { axisValue: number; value: [number, number | null]; seriesName: string }[]) => params.map(point => `${formatDateTime(point.axisValue)}\n${point.seriesName}: ${point.value[1] == null ? '—' : show(point.value[1])}`).join('\n'), axisPointer: { label: { formatter: (value: { value: number | string }) => formatDateTime(Number(value.value)) } }, valueFormatter: (value: unknown) => typeof value === 'number' ? show(value) : '—', backgroundColor: color('--surface'), borderColor: color('--border'), textStyle: { color: color('--ink') } }, xAxis: { type: 'time', min: props.range?.[0], max: props.range?.[1], axisLine: { lineStyle: { color: color('--border') } }, axisLabel: { color: color('--muted'), hideOverlap: true, formatter: (value: number) => formatChartTime(value, span) }, splitLine: { show: false } }, yAxis: { type: 'value', min: props.max === undefined ? undefined : 0, max: props.max, name: props.unit || '', axisLabel: { color: color('--muted'), formatter: show }, splitLine: { lineStyle: { color: color('--border'), type: 'dashed' } } }, series: [{ type: 'line', name: props.label, data: props.points, connectNulls: false, showSymbol: false, lineStyle: { color: color('--primary'), width: 2 }, itemStyle: { color: color('--primary') }, markArea: { silent: true, itemStyle: { color: color('--chart-gap'), decal: { symbol: 'rect', dashArrayX: [1, 0], dashArrayY: [3, 3], rotation: -Math.PI / 4, color: color('--muted') } }, data: (props.gaps || []).map(([from, to]) => [{ xAxis: from }, { xAxis: to }]) } }] }, true);
}
onMounted(async () => {
    try {
        const { init } = await import('../utils/metricChart');
        if (disposed || !el.value) return;
        chart = init(el.value);
        resize = new ResizeObserver(() => chart?.resize());
        resize.observe(el.value);
        appearance = new MutationObserver(draw);
        appearance.observe(document.documentElement, { attributes: true, attributeFilter: ['class', 'data-density'] });
        draw();
    } catch {
        if (!disposed) failed.value = true;
    } finally {
        if (!disposed) loading.value = false;
    }
});
watch(() => [props.points, props.gaps, props.range, props.label, props.unit, props.max, locale.value], draw, { deep: true });
onBeforeUnmount(() => { disposed = true; resize?.disconnect(); appearance?.disconnect(); chart?.dispose(); });
</script>
<template>
  <div class="metric-chart-container" :aria-busy="loading">
    <p v-if="loading || failed" role="status">{{ t(loading ? 'app.loading' : 'app.error') }}</p>
    <div ref="el" class="metric-chart" role="img" :aria-label="label" />
  </div>
</template>
