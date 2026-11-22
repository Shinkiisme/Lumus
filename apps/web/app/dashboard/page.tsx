import Link from 'next/link';
import { redirect } from 'next/navigation';
import { Brand } from '../../components/brand';
import { Workspace } from '../../components/workspace';
import { defaults, type Deadline, type Device, type Settings, type Sync } from '../../lib/types';
import { serverSupabase } from '../../lib/supabase';

export default async function Dashboard() {
  const supabase = await serverSupabase();
  if (!supabase) return <main className="content-width setup">
    <div className="setup-card">
      <Brand />
      <h1>Chưa kết nối Supabase</h1>
      <p>Thêm địa chỉ project và publishable key vào cấu hình web để bật đăng nhập Google và đồng bộ dữ liệu.</p>
      <div className="setup-checklist">
        <span>1. Sao chép <code>apps/web/.env.example</code> → <code>apps/web/.env.local</code></span>
        <span>2. Điền <code>NEXT_PUBLIC_SUPABASE_URL</code> &amp; <code>NEXT_PUBLIC_SUPABASE_PUBLISHABLE_KEY</code></span>
      </div>
      <div className="setup-actions">
        <Link href="/" className="button primary">Về trang chủ</Link>
        <Link href="/?info=setup" className="button subtle">Xem hướng dẫn kết nối</Link>
      </div>
    </div>
  </main>;

  const { data: { user } } = await supabase.auth.getUser();
  if (!user) redirect('/');
  const [deadlines, sync, devices, settings] = await Promise.all([
    supabase.from('deadlines').select('external_id,title,course_id,course_name,due_at,source_url,completion_state,last_synced_at').order('due_at'),
    supabase.from('sync_state').select('status,last_attempt_at,last_success_at').maybeSingle(),
    supabase.from('extension_devices').select('id,label,created_at,last_seen_at').order('created_at'),
    supabase.from('user_settings').select('theme,language,timezone,sync_interval,reminders_enabled,reminder_hours').maybeSingle(),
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
    loadError={Boolean(deadlines.error || sync.error || devices.error || settings.error)} />;
}
