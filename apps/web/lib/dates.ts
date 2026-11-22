import type { Language } from './types';

export const hour = 60 * 60 * 1000;
export const day = 24 * hour;

export function dayKey(value: Date | number, timezone: string) {
  const parts = new Intl.DateTimeFormat('en-CA', {
    timeZone: timezone, year: 'numeric', month: '2-digit', day: '2-digit',
  }).formatToParts(value);
  const read = (name: string) => parts.find((part) => part.type === name)?.value;
  return read('year') + '-' + read('month') + '-' + read('day');
}

export function dateKey(value: Date | number) {
  return new Date(value).toISOString().slice(0, 10);
}

export function weekStart(value: number) {
  const offset = (new Date(value).getUTCDay() + 6) % 7;
  return value - day * offset;
}

export function formatTime(value: number | string, locale: Language, timezone: string) {
  return new Intl.DateTimeFormat(locale, {
    day: 'numeric', month: 'short', hour: '2-digit', minute: '2-digit', timeZone: timezone,
  }).format(typeof value === 'string' ? new Date(value) : value);
}

export function countdown(delta: number, language: Language) {
  const abs = Math.abs(delta);
  const amount = Math.max(1, Math.floor(abs / (abs >= day ? day : abs >= hour ? hour : 60_000)));
  const unit = abs >= day ? 'day' : abs >= hour ? 'hour' : 'minute';
  return new Intl.RelativeTimeFormat(language, { style: 'short' }).format(Math.sign(delta || 1) * amount, unit);
}
