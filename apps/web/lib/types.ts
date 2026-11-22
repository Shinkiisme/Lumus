export type Language = 'vi' | 'en';
export type Settings = {
  theme: 'system' | 'light' | 'dark';
  language: Language;
  timezone: string;
  sync_interval: number;
  reminders_enabled: boolean;
  reminder_hours: number[];
};
export const defaults: Settings = {
  theme: 'system', language: 'vi', timezone: 'Asia/Ho_Chi_Minh', sync_interval: 15,
  reminders_enabled: false, reminder_hours: [24, 6, 1],
};
export const reminderOptions = [48, 24, 12, 6, 4, 3, 2, 1] as const;

export type Deadline = {
  external_id: string;
  title: string;
  course_id: number;
  course_name: string;
  due_at: string;
  source_url: string;
  completion_state: 'not_submitted' | 'draft' | 'reopened' | 'unknown';
  last_synced_at: string;
};
export type Sync = {
  status: string;
  last_attempt_at: string | null;
  last_success_at: string | null;
};
export type Device = { id: string; label: string; created_at: string; last_seen_at: string | null };
