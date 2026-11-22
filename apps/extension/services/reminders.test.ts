import { describe, expect, it } from 'vitest';
import { dueReminders, hour } from './reminders';

const now = 1_000 * hour;
const base = { enabled: true, hours: [24, 6, 1] };

describe('dueReminders', () => {
  it('reminds once with the closest reached time and skips seen or past deadlines', () => {
    const r = { ...base, deadlines: [{ id: 'a', title: 'A', due: now + 5 * hour }, { id: 'b', title: 'B', due: now + 30 * hour }, { id: 'c', title: 'C', due: now - hour }] };
    const first = dueReminders(r, now, {});
    expect(first.map((x) => x.id)).toEqual(['a']);
    expect(first[0]?.keys).toHaveLength(2);
    const seen = Object.fromEntries(first[0]!.keys.map((k) => [k, 1]));
    expect(dueReminders(r, now, seen)).toEqual([]);
  });
});
