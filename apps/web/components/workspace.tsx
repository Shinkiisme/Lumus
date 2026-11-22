'use client';

import Link from 'next/link';
import { useRouter, useSearchParams } from 'next/navigation';
import { useEffect, useState } from 'react';
import { CalendarDays, ClipboardList, RefreshCw, Settings2 } from 'lucide-react';
import { Brand } from './brand';
import { CalendarView } from './calendar-view';
import { DeadlineView } from './deadline-view';
import { Connection, WorkspaceSettings } from './workspace-settings';
import { formatTime, pushUrl } from '../lib/dates';
import { coursesUrl } from '../lib/config';
import type { Deadline, Device, Settings, Sync } from '../lib/types';

type Props = {
  deadlines: Deadline[]; sync: Sync | null; devices: Device[]; settings: Settings; email: string;
  loadError: boolean; initialTime: number;
};

export function Workspace({ deadlines, sync, devices, settings, email, loadError, initialTime }: Props) {
  // The page already holds every tab's data, so tabs switch via history.pushState without a server round trip.
  const params = useSearchParams();
  const requested = params.get('view');
  const view = requested === 'calendar' || requested === 'settings' ? requested : 'deadlines';
  const assignment = params.get('assignment') ?? '';
  const focused = /^assign:[1-9][0-9]{0,14}$/.test(assignment) ? assignment : '';
  const t = (vi: string, en: string) => settings.language === 'en' ? en : vi;
  const preferences = settings;
  const router = useRouter();
  const [now, setNow] = useState(initialTime);
  const [online, setOnline] = useState(true);
  const [course, setCourse] = useState('');

  useEffect(() => {
    document.documentElement.dataset.theme = preferences.theme;
    document.documentElement.lang = preferences.language;
  }, [preferences.theme, preferences.language]);

  useEffect(() => {
    if ('serviceWorker' in navigator) {
      void navigator.serviceWorker.register('/sw.js').catch(() => undefined);
    }
  }, []);

  useEffect(() => {
    const update = () => { setOnline(navigator.onLine); setNow(Date.now()); };
    update();
    const timer = setInterval(() => {
      update();
      if (document.visibilityState === 'visible' && navigator.onLine) router.refresh();
    }, 60_000);
    window.addEventListener('online', update);
    window.addEventListener('offline', update);
    return () => {
      clearInterval(timer);
      window.removeEventListener('online', update);
      window.removeEventListener('offline', update);
    };
  }, [router]);

  const timezone = preferences.timezone;
  const language = preferences.language;
  const lastSuccess = sync?.last_success_at ? Date.parse(sync.last_success_at) : null;
  const isStale = lastSuccess !== null && now - lastSuccess > (preferences.sync_interval * 2 + 5) * 60_000;
  const status = !devices.length ? t('Chưa ghép extension', 'Extension not paired') : (
    sync?.status === 'login_required' ? t('Cần đăng nhập Courses', 'Courses login required') :
    sync?.status === 'account_mismatch' ? t('Sai tài khoản Courses', 'Different Courses account') :
    sync?.status === 'syncing' && sync?.last_attempt_at && now - Date.parse(sync.last_attempt_at) < 180_000 ? t('Đang đồng bộ', 'Syncing') :
    sync?.status === 'failed' ? t('Đồng bộ gặp lỗi', 'Sync failed') :
    (sync?.status === 'partial' || sync?.status === 'scoped') ? t('Đồng bộ một phần', 'Partially synced') :
    isStale ? t('Dữ liệu cần cập nhật', 'Data outdated') :
    lastSuccess === null ? t('Chờ lần đồng bộ đầu', 'Waiting for first sync') : t('Đã kết nối', 'Connected')
  );
  const syncedAt = lastSuccess === null ? t('Chưa đồng bộ thành công', 'No successful sync yet') : t('Đồng bộ lúc ', 'Last synced ') + formatTime(lastSuccess, language, timezone);
  const statusGood = Boolean(devices.length && sync?.status === 'connected' && !isStale);

  const activeCourse = deadlines.some((entry) => String(entry.course_id) === course) ? course : '';
  const nav = [
    ['deadlines', t('Hạn nộp', 'Deadlines'), ClipboardList],
    ['calendar', t('Lịch', 'Calendar'), CalendarDays],
    ['settings', t('Cài đặt', 'Settings'), Settings2],
  ] as const;
  const heading = nav.find(([value]) => value === view)?.[1];

  return <div className="workspace">
    <aside className="sidebar">
      <Brand />
      <nav aria-label={t('Điều hướng', 'Navigation')}>
        {nav.map(([value, label, Icon]) =>
          <Link key={value} href={value === 'deadlines' ? '/dashboard' : '/dashboard?view=' + value} aria-current={value === view ? 'page' : undefined}
            onClick={(event) => pushUrl(event, value === 'deadlines' ? '/dashboard' : '/dashboard?view=' + value)}>
            <Icon size={18} /><span>{label}</span>
          </Link>)}
      </nav>
      {email && <div className="sidebar-user" title={email}>
        <span className="sidebar-avatar" aria-hidden="true">{email[0]}</span>
        <span className="sidebar-email">{email}</span>
      </div>}
    </aside>
    <main className="workspace-main" id="main">
      <header className="workspace-header">
        <h1>{heading}</h1>
        <div className="workspace-sync">
          <span className="sync-label" data-connected={statusGood} title={syncedAt}><span className="status-dot" /><span>{status}</span>
            {lastSuccess !== null && <time dateTime={new Date(lastSuccess).toISOString()}>{formatTime(lastSuccess, language, timezone)}</time>}</span>
          <button className="button icon-button" title={t('Tải lại dữ liệu', 'Refresh data')} aria-label={t('Tải lại dữ liệu', 'Refresh data')} onClick={() => router.refresh()}><RefreshCw size={17} /></button>
        </div>
      </header>
      {!online ? <p className="notice" role="status">{t('Đang ngoại tuyến. Dữ liệu có thể đã cũ.', 'Offline. Data may be out of date.')}</p> :
      loadError ? <p className="notice error" role="alert">{t('Chưa tải đủ dữ liệu. Hãy tải lại.', 'Some data could not be loaded. Try refreshing.')}</p> :
      sync?.status === 'login_required' && devices.length > 0 ?
        <p className="notice" role="status"><a href={coursesUrl} target="_blank" rel="noreferrer">{t('Đăng nhập lại Courses để cập nhật hạn nộp', 'Sign back into Courses to update deadlines')}</a></p> : null}
      {online && !loadError && sync?.status === 'account_mismatch' && devices.length > 0 &&
        <p className="notice error" role="alert">{t('Hãy mở tài khoản Courses đã dùng để đồng bộ.', 'Sign into the Courses account used for earlier syncs.')}</p>}
      {view === 'settings' ? <WorkspaceSettings preferences={preferences} devices={devices} email={email} hasSync={Boolean(sync)} /> :
        view === 'calendar' ? <CalendarView deadlines={deadlines} locale={language} timezone={timezone} now={now} course={activeCourse} setCourse={setCourse} /> :
          !loadError && !devices.length && !deadlines.length && lastSuccess === null ? <Connection locale={language} /> :
            <DeadlineView key={focused} deadlines={deadlines} locale={language} timezone={timezone} now={now}
              lastSuccess={lastSuccess} focused={focused} course={focused ? '' : activeCourse} setCourse={setCourse} loadError={loadError} />}
    </main>
  </div>;
}
