'use client';

import { useRouter } from 'next/navigation';
import { useState, type FormEvent } from 'react';
import { ArrowUpRight, Copy, Link2 } from 'lucide-react';
import { deleteAccount, mintPairing, removePushSubscription, resetCourses, revokeDevice, savePushSubscription, saveSettings, signOut } from '../app/actions';
import { coursesUrl, extensionUrl, vapidPublicKey } from '../lib/config';
import { formatTime } from '../lib/dates';
import { reminderOptions, type Device, type Language, type Settings } from '../lib/types';
import { PageControls } from './viewport-list';

export function Connection({ locale }: { locale: Language }) {
  const t = (vi: string, en: string) => locale === 'en' ? en : vi;
  const [code, setCode] = useState('');
  const [pending, setPending] = useState(false);
  const [message, setMessage] = useState('');

  async function createCode() {
    setPending(true);
    setMessage('');
    try {
      const result = await mintPairing();
      if (result.ok) setCode(result.code);
      else setMessage(t('Chưa tạo được mã. Thử lại sau.', 'Could not create a code. Try again.'));
    } catch {
      setMessage(t('Chưa tạo được mã. Thử lại sau.', 'Could not create a code. Try again.'));
    } finally {
      setPending(false);
    }
  }

  async function copyCode() {
    try {
      await navigator.clipboard.writeText(code);
      setMessage(t('Đã sao chép mã.', 'Code copied.'));
    } catch {
      setMessage(t('Chọn mã trong ô rồi sao chép.', 'Select and copy the code from the field.'));
    }
  }

  return <section className="connection-panel">
    <div>
      <h2><Link2 size={20} />{t('Ghép extension', 'Pair the extension')}</h2>
      <p>{t('Đăng nhập Courses trên Chrome hoặc Brave, rồi dán mã vào extension CourseFlow.', 'Sign into Courses in Chrome or Brave, then paste the code into the CourseFlow extension.')}</p>
      <div className="connection-links">
        {extensionUrl && <a href={extensionUrl} target="_blank" rel="noreferrer">{t('Cài extension', 'Install extension')} <ArrowUpRight size={15} /></a>}
        <a href={coursesUrl} target="_blank" rel="noreferrer">{t('Mở Courses', 'Open Courses')} <ArrowUpRight size={15} /></a>
      </div>
    </div>
    <div>
      {code && <div className="pair-code">
        <label className="sr-only" htmlFor="pair-code-value">{t('Mã ghép nối', 'Pairing code')}</label>
        <input id="pair-code-value" value={code} readOnly onFocus={(event) => event.target.select()} />
        <button className="button icon-button" aria-label={t('Sao chép mã', 'Copy code')} onClick={() => void copyCode()}><Copy size={18} /></button>
      </div>}
      <button className={'button ' + (code ? 'subtle' : 'primary')} disabled={pending} onClick={() => void createCode()}>
        {pending ? t('Đang tạo…', 'Creating…') : code ? t('Tạo mã mới', 'Generate a new code') : t('Tạo mã ghép nối', 'Generate pairing code')}
      </button>
      {code && <small className="muted">{t('Mã dùng một lần, hết hạn sau 10 phút.', 'Code can be used once and expires after 10 minutes.')}</small>}
      {message && <small role="status">{message}</small>}
    </div>
  </section>;
}

export function WorkspaceSettings({ preferences, devices, email, hasSync }: {
  preferences: Settings; devices: Device[]; email: string; hasSync: boolean;
}) {
  const t = (vi: string, en: string) => preferences.language === 'en' ? en : vi;
  const router = useRouter();
  const [result, setResult] = useState('');
  const [busy, setBusy] = useState(false);
  const [pushStatus, setPushStatus] = useState('');
  const [section, setSection] = useState<'display' | 'reminders' | 'devices' | 'account'>('display');
  const [pairing, setPairing] = useState(false);
  const [devicePage, setDevicePage] = useState(0);
  const timezones = [...new Set(['Asia/Ho_Chi_Minh', 'UTC', ...Intl.supportedValuesOf('timeZone')])];
  const tabs = [
    ['display', t('Hiển thị', 'Display')], ['reminders', t('Nhắc hạn', 'Reminders')],
    ['devices', 'Extension'], ['account', t('Tài khoản', 'Account')],
  ] as const;
  const devicePages = Math.max(1, Math.ceil(devices.length / 3));
  const currentDevicePage = Math.min(devicePage, devicePages - 1);

  async function change(operation: () => Promise<boolean>, success: string, failure: string) {
    setBusy(true);
    setResult('');
    try {
      const ok = await operation();
      setResult(ok ? success : failure);
      if (ok) router.refresh();
    } catch {
      setResult(failure);
    } finally {
      setBusy(false);
    }
  }

  function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const data = new FormData(event.currentTarget);
    void change(() => saveSettings(data), t('Đã lưu thiết lập.', 'Settings saved.'), t('Không lưu được thiết lập. Kiểm tra múi giờ và mốc nhắc.', 'Settings were not saved. Check the time zone and reminder times.'));
  }

  async function signOutOnDevice() {
    setBusy(true);
    try {
      if ('serviceWorker' in navigator) {
        const registration = await navigator.serviceWorker.getRegistration('/');
        const subscription = await registration?.pushManager?.getSubscription();
        if (subscription) {
          await removePushSubscription(subscription.endpoint).catch(() => false);
          await subscription.unsubscribe();
        }
      }
    } finally {
      await signOut();
    }
  }

  async function configurePush(enabled: boolean) {
    if (!vapidPublicKey || !('serviceWorker' in navigator) || !('PushManager' in window) || !('Notification' in window)) {
      setPushStatus(t('Web Push chưa khả dụng ở đây. Trên iOS, hãy mở từ biểu tượng thêm vào Màn hình chính.', 'Web Push is unavailable here. On iOS, open CourseFlow from its Home Screen icon.'));
      return;
    }
    setBusy(true);
    setPushStatus('');
    try {
      if (enabled && await Notification.requestPermission() !== 'granted') {
        setPushStatus(t('Trình duyệt chưa cho phép thông báo.', 'Your browser has not allowed notifications.'));
        return;
      }
      await navigator.serviceWorker.register('/sw.js', { updateViaCache: 'none' });
      const worker = await navigator.serviceWorker.ready;
      const existing = await worker.pushManager.getSubscription();
      if (enabled) {
        const key = Uint8Array.from(atob(vapidPublicKey.replace(/-/g, '+').replace(/_/g, '/')), (character) => character.charCodeAt(0));
        if (existing && await savePushSubscription(existing.toJSON())) {
          setPushStatus(t('Đã đăng ký thiết bị này.', 'This device is registered.'));
          return;
        }
        if (existing) await existing.unsubscribe();
        const subscription = await worker.pushManager.subscribe({ userVisibleOnly: true, applicationServerKey: key });
        if (!await savePushSubscription(subscription.toJSON())) {
          await subscription.unsubscribe();
          throw new Error('Registration failed');
        }
        setPushStatus(t('Đã đăng ký thiết bị này.', 'This device is registered.'));
      } else {
        if (existing) {
          if (!await removePushSubscription(existing.endpoint)) throw new Error('Removal failed');
          await existing.unsubscribe();
        }
        setPushStatus(t('Thiết bị này đã ngừng nhận thông báo.', 'This device will no longer receive notifications.'));
      }
    } catch {
      setPushStatus(t('Không cập nhật được thiết bị. Hãy thử lại.', 'Unable to update this device. Try again.'));
    } finally {
      setBusy(false);
    }
  }

  return <div className="settings workspace-view">
    <div className="view-switch" aria-label={t('Mục cài đặt', 'Settings sections')}>
      {tabs.map(([id, label]) => <button key={id} type="button" aria-pressed={section === id} disabled={busy}
        onClick={() => { setSection(id); setPairing(false); setResult(''); }}>{label}</button>)}
    </div>
    {section === 'display' && <section className="settings-panel">
      <h2>{t('Hiển thị và đồng bộ', 'Display and sync')}</h2>
      <form onSubmit={submit} className="settings-box settings-fields">
        <input type="hidden" name="section" value="display" />
        <label>{t('Giao diện', 'Theme')}<select name="theme" defaultValue={preferences.theme}>
          <option value="system">{t('Theo hệ thống', 'System')}</option><option value="light">{t('Sáng', 'Light')}</option><option value="dark">{t('Tối', 'Dark')}</option>
        </select></label>
        <label>{t('Ngôn ngữ', 'Language')}<select name="language" defaultValue={preferences.language}>
          <option value="vi">Tiếng Việt</option><option value="en">English</option>
        </select></label>
        <label>{t('Múi giờ', 'Time zone')}<input name="timezone" list="time-zone-options" required defaultValue={preferences.timezone} />
          <datalist id="time-zone-options">{timezones.map((zone) => <option key={zone} value={zone} />)}</datalist>
        </label>
        <label>{t('Tần suất đồng bộ', 'Sync interval')}<select name="sync_interval" defaultValue={preferences.sync_interval}>
          {[15, 30, 60].map((minutes) => <option key={minutes} value={minutes}>{minutes} {t('phút', 'minutes')}</option>)}
        </select></label>
        <button className="button primary" disabled={busy}>{t('Lưu thiết lập', 'Save settings')}</button>
      </form>
    </section>}
    {section === 'reminders' && <section className="settings-panel">
      <h2>{t('Thông báo hạn nộp', 'Deadline reminders')}</h2>
      <form onSubmit={submit} className="settings-box">
        <input type="hidden" name="section" value="reminders" />
        <fieldset>
          <legend>{t('Nhắc trước hạn', 'Reminders before deadlines')}</legend>
          <label className="checkbox"><input name="reminders_enabled" type="checkbox" defaultChecked={preferences.reminders_enabled} />{t('Bật thông báo deadline', 'Enable deadline reminders')}</label>
          <div className="reminder-options">
            {reminderOptions.map((hour) => <label className="checkbox" key={hour}>
              <input name="reminder_hours" type="checkbox" value={hour} defaultChecked={preferences.reminder_hours.includes(hour)} />{hour} {t('giờ', 'h')}
            </label>)}
          </div>
        </fieldset>
        <button className="button primary" disabled={busy}>{t('Lưu thiết lập', 'Save settings')}</button>
      </form>
      <div className="settings-device-actions">
        <h3>{t('Thiết bị này', 'This device')}</h3>
        <div className="settings-actions">
          <button className="button subtle" disabled={busy || !vapidPublicKey} onClick={() => void configurePush(true)}>{t('Đăng ký', 'Register')}</button>
          <button className="button subtle" disabled={busy || !vapidPublicKey} onClick={() => void configurePush(false)}>{t('Hủy đăng ký', 'Unregister')}</button>
        </div>
        {!vapidPublicKey && <p className="view-feedback">{t('Máy chủ chưa cấu hình Web Push.', 'Web Push is not configured on the server.')}</p>}
        {pushStatus && <p className="view-feedback" role="status">{pushStatus}</p>}
      </div>
    </section>}
    {section === 'devices' && <section className="settings-panel">
      <div className="settings-title">
        <h2>{t('Extension đã ghép', 'Paired extensions')}</h2>
        {devices.length > 0 && <button className="button subtle" type="button" onClick={() => setPairing(!pairing)}>
          {pairing ? t('Về danh sách', 'Back to devices') : t('Ghép mới', 'Pair extension')}
        </button>}
      </div>
      {(!devices.length || pairing) ? <Connection locale={preferences.language} /> : <>
        <ul className="device-list">{devices.slice(currentDevicePage * 3, (currentDevicePage + 1) * 3).map((device) => <li key={device.id}>
          <span><strong>{device.label}</strong><small>{formatTime(device.last_seen_at ?? device.created_at, preferences.language, preferences.timezone)}</small></span>
          <button className="button subtle" disabled={busy}
            onClick={() => void change(() => revokeDevice(device.id), t('Đã thu hồi quyền.', 'Access revoked.'), t('Không ngắt được thiết bị.', 'Could not disconnect the device.'))}>{t('Ngắt kết nối', 'Disconnect')}</button>
        </li>)}</ul>
        {devicePages > 1 && <PageControls page={currentDevicePage} pages={devicePages} onChange={setDevicePage} locale={preferences.language} />}
      </>}
      {devices.length === 0 && hasSync && <button className="button danger" disabled={busy} onClick={() => {
          if (window.confirm(t('Xóa deadline đã đồng bộ để kết nối một tài khoản Courses khác?', 'Remove synced deadlines so you can connect a different Courses account?'))) {
            void change(resetCourses, t('Đã đặt lại kết nối Courses.', 'Courses connection reset.'), t('Hãy ngắt tất cả extension trước khi đặt lại.', 'Disconnect all extensions before resetting.'));
          }
        }}>{t('Đặt lại tài khoản Courses', 'Reset Courses account')}</button>}
    </section>}
    {section === 'account' && <section className="settings-panel">
      <h2>{t('Tài khoản', 'Account')}</h2>
      <p className="muted">{email}</p>
      <div className="settings-actions">
        <button className="button subtle" disabled={busy} onClick={() => void signOutOnDevice()}>
          {t('Đăng xuất', 'Sign out')}
        </button>
        <button className="button danger" disabled={busy} onClick={() => {
          if (window.confirm(t('Xóa tài khoản CourseFlow và toàn bộ dữ liệu liên quan?', 'Delete your CourseFlow account and all associated data?'))) {
            void change(deleteAccount, '', t('Không xóa được. Hãy thử lại.', 'Unable to delete the account. Try again.'));
          }
        }}>{t('Xóa tài khoản', 'Delete account')}</button>
      </div>
    </section>}
    {result && <p className="view-feedback" role="status">{result}</p>}
  </div>;
}
