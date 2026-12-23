import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import { docker, isBackendError, type DockerOverview, type DockerStats } from '../api';
import { useDocker } from '../stores/docker';
import { useSudo } from '../stores/sudo';

/** Owned by the visible Docker view: no timer or result survives unmount. */
export function useDockerOverview() {
  const state = useDocker(), sudo = useSudo();
  const overview = ref<DockerOverview>(), samples = ref<DockerStats[]>([]);
  const loading = ref(false), error = ref(''), statsError = ref('');
  const elevated = computed(() => !!state.sudoHosts[state.hostId]);
  let timer: ReturnType<typeof setTimeout> | undefined, disposed = false, generation = 0;
  const visible = () => document.visibilityState !== 'hidden';
  function clearPoll() { clearTimeout(timer); timer = undefined; }
  async function sample(ticket: number, host: string, useSudo: boolean) {
    if (disposed || ticket !== generation || !visible()) return;
    try {
      const result = await docker.stats(host, useSudo);
      if (disposed || ticket !== generation) return;
      samples.value = result; statsError.value = '';
    } catch (e) {
      if (disposed || ticket !== generation) return;
      samples.value = []; statsError.value = isBackendError(e) ? e.code : 'docker_command';
      return; // Explicit refresh retries errors; avoid repeated background prompts.
    }
    if (!disposed && ticket === generation && visible()) timer = setTimeout(() => void sample(ticket, host, useSudo), 5000);
  }
  async function refresh() {
    const ticket = ++generation, host = state.hostId, useSudo = elevated.value;
    clearPoll(); samples.value = []; statsError.value = ''; error.value = ''; overview.value = undefined;
    loading.value = !!host;
    if (!host) return;
    try {
      const result = await sudo.run(host, () => docker.overview(host, useSudo));
      if (disposed || ticket !== generation) return;
      overview.value = result;
      if (result.available && !result.needs_sudo && visible()) void sample(ticket, host, useSudo);
    } catch (e) { if (!disposed && ticket === generation) error.value = isBackendError(e) ? e.code : 'docker_command'; }
    finally { if (!disposed && ticket === generation) loading.value = false; }
  }
  function visibility() {
    clearPoll(); generation++;
    if (visible()) void refresh();
  }
  watch(() => [state.hostId, elevated.value], () => void refresh(), { immediate: true });
  onMounted(() => document.addEventListener('visibilitychange', visibility));
  onBeforeUnmount(() => { disposed = true; generation++; clearPoll(); document.removeEventListener('visibilitychange', visibility); });
  return { overview, samples, loading, error, statsError, elevated, refresh };
}
