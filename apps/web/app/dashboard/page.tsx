import Link from 'next/link';
import { redirect } from 'next/navigation';
import { Brand } from '../../components/brand';
import { Workspace } from '../../components/workspace';
import { defaults, type Deadline, type Device, type Settings, type Sync } from '../../lib/types';
import { serverSupabase } from '../../lib/supabase';

export default async function Dashboard({ searchParams }: {
  searchParams: Promise<{ view?: string; assignment?: string }>;
}) {
  const supabase = await serverSupabase();
  if (!supabase) return <main className="content-width setup">
    <Brand />
    <h1>Chưa kết nối Supabase</h1>
    <p>Thêm địa chỉ project và publishable key vào cấu hình web để bật đăng nhập Google.</p>
    <Link href="/" className="button subtle">Về trang chủ</Link>
  </main>;

  const { data: { user } } = await supabase.auth.getUser();
  if (!user) redirect('/');
  const [deadlines, sync, devices, settings, search] = await Promise.all([
    supabase.from('deadlines').select('external_id,title,course_id,course_name,due_at,source_url,completion_state,last_synced_at').order('due_at'),
    supabase.from('sync_state').select('status,last_attempt_at,last_success_at').maybeSingle(),
    supabase.from('extension_devices').select('id,label,created_at,last_seen_at').order('created_at'),
    supabase.from('user_settings').select('theme,language,timezone,sync_interval,reminders_enabled,reminder_hours').maybeSingle(),
    searchParams,
  ]);
  const preferences = { ...defaults, ...settings.data } as Settings;
  try {
    new Intl.DateTimeFormat('vi', { timeZone: preferences.timezone });
  } catch {
    preferences.timezone = defaults.timezone;
  }
  return <Workspace deadlines={(deadlines.data ?? []) as Deadline[]} sync={sync.data as Sync | null}
    devices={(devices.data ?? []) as Device[]} settings={preferences}
    email={user.email ?? ''} initialTime={Date.now()}
    loadError={Boolean(deadlines.error || sync.error || devices.error || settings.error)}
    view={search.view === 'calendar' || search.view === 'settings' ? search.view : 'deadlines'}
    focused={typeof search.assignment === 'string' && /^assign:[1-9][0-9]{0,14}$/.test(search.assignment) ? search.assignment : ''} />;
}
