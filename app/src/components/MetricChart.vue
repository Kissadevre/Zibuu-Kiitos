<script setup lang="ts">
import { onMounted, onBeforeUnmount, ref, watch } from 'vue';
import { init, use, type ECharts } from 'echarts/core';
import { LineChart } from 'echarts/charts';
import { GridComponent, TooltipComponent, MarkAreaComponent, AriaComponent } from 'echarts/components';
import { CanvasRenderer } from 'echarts/renderers';
use([LineChart, GridComponent, TooltipComponent, MarkAreaComponent, AriaComponent, CanvasRenderer]);
const props = defineProps<{
    points: [
        number,
        number | null
    ][];
    label: string;
    unit?: string;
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
let chart: ECharts | undefined, resize: ResizeObserver | undefined, appearance: MutationObserver | undefined;
function draw() {
    if (!el.value || !chart)
        return;
    const css = getComputedStyle(el.value), color = (name: string) => css.getPropertyValue(name).trim();
    chart.setOption({ animation: false, aria: { enabled: true, label: { description: props.label } }, textStyle: { fontFamily: css.fontFamily, color: color('--muted') }, grid: { left: 48, right: 16, top: 20, bottom: 32 }, tooltip: { trigger: 'axis', backgroundColor: color('--surface'), borderColor: color('--border'), textStyle: { color: color('--ink') } }, xAxis: { type: 'time', min: props.range?.[0], max: props.range?.[1], axisLine: { lineStyle: { color: color('--border') } }, axisLabel: { color: color('--muted') }, splitLine: { show: false } }, yAxis: { type: 'value', name: props.unit || '', axisLabel: { color: color('--muted') }, splitLine: { lineStyle: { color: color('--border'), type: 'dashed' } } }, series: [{ type: 'line', name: props.label, data: props.points, connectNulls: false, showSymbol: false, lineStyle: { color: color('--primary'), width: 2 }, itemStyle: { color: color('--primary') }, markArea: { silent: true, itemStyle: { color: color('--chart-gap'), decal: { symbol: 'rect', dashArrayX: [1, 0], dashArrayY: [3, 3], rotation: -Math.PI / 4, color: color('--muted') } }, data: (props.gaps || []).map(([from, to]) => [{ xAxis: from }, { xAxis: to }]) } }] }, true);
}
onMounted(() => { if (!el.value)
    return; chart = init(el.value); resize = new ResizeObserver(() => chart?.resize()); resize.observe(el.value); appearance = new MutationObserver(draw); appearance.observe(document.documentElement, { attributes: true, attributeFilter: ['class', 'data-density'] }); draw(); });
watch(() => [props.points, props.gaps, props.range], draw, { deep: true });
onBeforeUnmount(() => { resize?.disconnect(); appearance?.disconnect(); chart?.dispose(); });
</script>
<template>
  <div ref="el" class="metric-chart" role="img" :aria-label="label" />
</template>
