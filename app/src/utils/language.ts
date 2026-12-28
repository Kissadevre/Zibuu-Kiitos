import { app } from '../api';
import { FALLBACK, resolveLanguage, setLanguage } from '../i18n';

/** A failed settings/system-locale/language load always leaves usable Spanish. */
let generation = 0;
export async function applyLanguage(setting: string) {
  const ticket = ++generation;
  try {
    const system = await app.systemLocale();
    if (ticket === generation) await setLanguage(resolveLanguage(setting, system));
  } catch {
    if (ticket === generation) await setLanguage(FALLBACK);
  }
}
