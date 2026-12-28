import { i18n } from '../i18n';

// Read the reactive locale at call time, including inside computed values.
export const currentLocale = () => i18n.global.locale.value;
export const formatNumber = (value: number, options?: Intl.NumberFormatOptions) => new Intl.NumberFormat(currentLocale(), options).format(value);
export const formatDateTime = (value: number | Date, options: Intl.DateTimeFormatOptions = { dateStyle: 'short', timeStyle: 'short' }) => new Intl.DateTimeFormat(currentLocale(), options).format(value);
export const lowerCase = (value: string) => value.toLocaleLowerCase(currentLocale());
export const compareText = (a: string, b: string) => a.localeCompare(b, currentLocale());
export const formatPercentage = (value: number, minimumFractionDigits = 0) => formatNumber(value / 100, { style: 'percent', minimumFractionDigits, maximumFractionDigits: 1 }).replace(/\u00a0/g, ' ');
export function formatSize(value: number) {
  const power = Math.min(3, Math.max(0, Math.floor(Math.log2(Math.max(1, value)) / 10)));
  return `${formatNumber(value / 1024 ** power, { minimumFractionDigits: power ? 1 : 0, maximumFractionDigits: power ? 1 : 0 })} ${['B', 'KiB', 'MiB', 'GiB'][power]}`;
}

export const formatChartTime = (value: number, span: number) => formatDateTime(value, span <= 48 * 3600 * 1000 ? { hour: 'numeric', minute: '2-digit' } : { month: 'short', day: 'numeric' });
