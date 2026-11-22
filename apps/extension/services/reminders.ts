export const hour = 3_600_000;
export type Reminders = { enabled: boolean; hours: number[]; deadlines: Array<{ id: string; title: string; due: number }> };

// For each upcoming deadline, picks the closest reminder time already reached; earlier ones are marked as seen too.
export function dueReminders(reminders: Reminders, now: number, notified: Record<string, number>) {
  const out: Array<{ id: string; title: string; due: number; left: number; keys: string[] }> = [];
  for (const { id, title, due } of reminders.deadlines) {
    if (due <= now) continue;
    const hours = reminders.hours.filter((h) => due - h * hour <= now).sort((a, b) => a - b);
    const keys = hours.map((h) => `${id}|${due}|${h}`);
    if (keys[0] && !notified[keys[0]]) out.push({ id, title, due, left: Math.max(1, Math.round((due - now) / hour)), keys });
  }
  return out;
}
