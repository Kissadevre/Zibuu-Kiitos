import type { PrimeVueLocaleOptions } from "primevue/config";
import { createI18n } from "vue-i18n";
import { es } from "./locales";

/** Language of reference: always loaded, and shown where a text is missing. */
export const FALLBACK = "es";
/** Used when the system language is not available. */
const INTERNATIONAL = "en";

const names = import.meta.glob<string>("./locales/*/app.json", { eager: true, import: "language" });
const files = import.meta.glob<Record<string, unknown>>(
  ["./locales/*/*.json", "!./locales/es/*.json", "!./locales/*/native.json"],
  { import: "default" },
);
const code = (path: string) => path.split("/")[2]!;

/** One entry per folder in `locales/`, with its own name. */
export const languages = Object.entries(names)
  .map(([path, name]) => ({ code: code(path), name }))
  .sort((a, b) => a.name.localeCompare(b.name));

export const i18n = createI18n({
  legacy: false,
  locale: FALLBACK as string,
  fallbackLocale: FALLBACK,
  messages: { es } as Record<string, typeof es>,
});

/** `setting` is a language code or `system`; `system` is the system locale. */
export function resolveLanguage(setting: string, system: string | null) {
  const available = (value: string) => languages.some(language => language.code === value);
  if (setting !== "system") return available(setting) ? setting : FALLBACK;
  const primary = (system ?? "").toLowerCase().split(/[-_.@]/)[0]!;
  return available(primary) ? primary : INTERNATIONAL;
}

let requested = "";
/** Loads the language when needed and shows it; the last request wins. */
export async function setLanguage(language: string) {
  requested = language;
  if (!i18n.global.availableLocales.includes(language)) {
    const own = Object.entries(files).filter(([path]) => code(path) === language);
    const modules = await Promise.all(own.map(async ([path, load]) => [path.split("/")[3]!.slice(0, -5), await load()]));
    i18n.global.setLocaleMessage(language, Object.fromEntries(modules) as typeof es);
  }
  if (requested !== language) return;
  i18n.global.locale.value = language;
  document.documentElement.lang = language;
}

/** Keep PrimeVue placeholders literal: its components interpolate them themselves. */
export function primeLocale(): PrimeVueLocaleOptions {
  return (i18n.global.getLocaleMessage<typeof es>(i18n.global.locale.value).primeVue ?? es.primeVue) as PrimeVueLocaleOptions;
}
