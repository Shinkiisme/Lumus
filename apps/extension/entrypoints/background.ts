import { browser } from 'wxt/browser';
import { collectAssignments, coursesOrigin, microsoftLoginUrl } from '../services/moodle';
import { dueReminders, newDeadlines, type Reminders } from '../services/reminders';
import { configured, pairedDevice, webUrl, pairingCode, rpc, syncFinish, syncStart, type PairedDevice } from '../services/courseflow';

const intervalAlarm = 'courseflow-sync';
const retryAlarm = 'courseflow-retry';
const minute = 60_000;
const webOrigin = new URL(webUrl).origin;
const loginNotice = 'courseflow-login';
const remindAlarm = 'courseflow-remind';

type Status = 'waiting' | 'syncing' | 'connected' | 'scoped' | 'partial' | 'login_required' |
  'account_mismatch' | 'failed' | 'busy' | 'revoked';
type SyncMemory = { status: Status; lastSuccess?: number; lastAttempt?: number; failures?: number };

export default defineBackground(() => {
  let running: Promise<string | undefined> | undefined;
  let managedInterval: number | undefined;

  async function readStorage() {
    const storage = await browser.storage.local.get(['device', 'sync']);
    const device = pairedDevice.safeParse(storage.device);
    return { device: device.success ? device.data : undefined, sync: (storage.sync ?? { status: 'waiting' }) as SyncMemory };
  }

  async function writeStatus(previous: SyncMemory, status: Status, extra: Partial<SyncMemory> = {}) {
    await browser.storage.local.set({ sync: { ...previous, ...extra, status } });
  }

  async function schedule(interval: number) {
    const alarm = await browser.alarms.get(intervalAlarm);
    if (alarm?.periodInMinutes !== interval) {
      await browser.alarms.create(intervalAlarm, { periodInMinutes: interval });
    }
    if (!(await browser.alarms.get(remindAlarm))) await browser.alarms.create(remindAlarm, { periodInMinutes: 5 });
    managedInterval = interval;
  }

  async function disconnect() {
    await browser.alarms.clear(intervalAlarm);
    await browser.alarms.clear(retryAlarm);
    await browser.alarms.clear(remindAlarm);
    await browser.storage.local.remove(['device', 'sync', 'reminders', 'notified']);
  }

  async function handleResult(device: PairedDevice, memory: SyncMemory, status: Exclude<Status, 'busy' | 'syncing' | 'waiting'>) {
    if (status === 'revoked') return disconnect();
    const current = await readStorage();
    if (current.device?.device_id !== device.device_id) return;
    const failures = status === 'failed' || status === 'partial' ? (memory.failures ?? 0) + 1 : 0;
    await writeStatus(memory, status, { failures, lastSuccess: status === 'connected' ? Date.now() : memory.lastSuccess });
    if (failures) {
      await browser.alarms.create(retryAlarm, { delayInMinutes: Math.min(15, 2 ** Math.min(failures, 4)) });
    } else {
      await browser.alarms.clear(retryAlarm);
    }
  }

  async function run(trigger: string): Promise<string | undefined> {
    const { device, sync } = await readStorage();
    if (!device || !configured) return;
    if (trigger !== 'relogin' && Date.now() - (sync.lastAttempt ?? 0) < minute) return;
    if (trigger === 'visit' && sync.status !== 'login_required' &&
      Date.now() - (sync.lastAttempt ?? 0) < (managedInterval ?? 15) * minute) return;
    const memory = { ...sync, lastAttempt: Date.now() };
    try {
      const start = syncStart.parse(await rpc('begin_assignment_sync', { p_token: device.token }));
      if (start.status === 'revoked') return void await disconnect();
      await schedule(start.interval_minutes ?? 15);
      if (start.status === 'busy') return void await writeStatus(memory, 'busy');
      await writeStatus(memory, 'syncing');

      const result = await collectAssignments(start.watch, start.binding_salt);
      const payload = {
        p_token: device.token, p_run_id: start.run_id, p_status: result.status,
        p_account_hash: result.accountHash, p_active: result.active, p_completed: result.completed,
      };
      const finish = () => rpc('finish_assignment_sync', payload);
      const saved = syncFinish.parse(await finish().catch(async () => {
        await new Promise((resolve) => setTimeout(resolve, 1000));
        return finish();
      }));
      if (saved.status === 'obsolete') return void await writeStatus(memory, 'busy');
      await handleResult(device, memory, saved.status);
      // Partial or failed runs may miss deadlines, so only a complete sweep replaces the local list.
      if (saved.status === 'connected' || saved.status === 'scoped') {
        const { reminders: previous } = await browser.storage.local.get('reminders') as { reminders?: Reminders };
        const deadlines = result.active.map((item) => ({ id: item.external_id, title: item.title, due: Date.parse(item.due_at) }));
        const reminders: Reminders = { ...(start.reminders ?? { enabled: false, hours: [] }), deadlines };
        await browser.storage.local.set({ reminders });
        // A notification failure must not change the result of a completed sync.
        await announce(newDeadlines(previous, deadlines)).catch(() => undefined);
        await remind();
      }
      return saved.status;
    } catch {
      await handleResult(device, memory, 'failed');
      return 'failed';
    }
  }

  async function announce(fresh: Reminders['deadlines']) {
    const icon = browser.runtime.getURL('/icon/128.png');
    const when = (due: number) => new Date(due).toLocaleString('vi-VN', { timeZone: 'Asia/Ho_Chi_Minh', hour: '2-digit', minute: '2-digit', day: '2-digit', month: '2-digit' });
    if (fresh.length > 3) {
      await browser.notifications.create('new-batch', { type: 'basic', iconUrl: icon, title: `${fresh.length} bài tập mới`, message: 'Bấm để xem trong CourseFlow.' });
      return;
    }
    for (const { id, title, due } of fresh) {
      await browser.notifications.create('new-' + id, { type: 'basic', iconUrl: icon, title: 'Bài tập mới: ' + title, message: 'Hạn ' + when(due) });
    }
  }

  async function remind() {
    const { reminders, sync: state, notified = {} } = await browser.storage.local.get(['reminders', 'sync', 'notified']) as
      { reminders?: Reminders; sync?: SyncMemory; notified?: Record<string, number> };
    const now = Date.now();
    // Same freshness rule as the server: stale data could remind about work that was already submitted.
    if (!reminders?.enabled || now - (state?.lastSuccess ?? 0) > ((managedInterval ?? 15) * 2 + 5) * minute) return;
    for (const key of Object.keys(notified)) if ((notified[key] ?? 0) < now) delete notified[key];
    for (const { id, title, due, left, keys } of dueReminders(reminders, now, notified)) {
      for (const key of keys) notified[key] = due;
      await browser.notifications.create('due-' + id, {
        type: 'basic', iconUrl: browser.runtime.getURL('/icon/128.png'), title,
        message: `Còn khoảng ${left} giờ · hạn ${new Date(due).toLocaleString('vi-VN', { timeZone: 'Asia/Ho_Chi_Minh', hour: '2-digit', minute: '2-digit', day: '2-digit', month: '2-digit' })}`,
      });
    }
    await browser.storage.local.set({ notified });
  }

  // Opens the Microsoft sign-in in a background tab; it only completes unattended while the browser's Microsoft session is valid.
  async function relogin() {
    const url = await microsoftLoginUrl(AbortSignal.timeout(10_000)).catch(() => undefined);
    if (!url) return false;
    const tab = await browser.tabs.create({ url, active: false });
    const back = new Promise<boolean>((resolve) => {
      const done = (value: boolean) => { browser.tabs.onUpdated.removeListener(listener); clearTimeout(timer); resolve(value); };
      const listener = (id: number, change: { status?: string }, updated: { url?: string }) => {
        if (id !== tab.id || change.status !== 'complete' || !updated.url?.startsWith(coursesOrigin + '/')) return;
        done(!new URL(updated.url).pathname.startsWith('/login/'));
      };
      const timer = setTimeout(() => done(false), 30_000);
      browser.tabs.onUpdated.addListener(listener);
    });
    const ok = await back;
    if (tab.id !== undefined) await browser.tabs.remove(tab.id).catch(() => undefined);
    return ok;
  }

  async function webVisit() {
    if (await sync('web') !== 'login_required') return;
    // Without this guard a Microsoft prompt that needs a human would reopen a tab on every page load.
    const last = Number((await browser.storage.local.get('relogin')).relogin ?? 0);
    if (Date.now() - last < 10 * minute) return;
    await browser.storage.local.set({ relogin: Date.now() });
    if (await relogin() && await sync('relogin') !== 'login_required') return;
    await browser.notifications.create(loginNotice, {
      type: 'basic', iconUrl: browser.runtime.getURL('/icon/128.png'),
      title: 'CourseFlow cần đăng nhập Courses', message: 'Bấm để đăng nhập lại, CourseFlow sẽ đồng bộ tiếp.',
    });
  }

  function sync(trigger: string) {
    running ??= run(trigger).finally(() => { running = undefined; });
    return running;
  }

  async function setup() {
    await browser.storage.local.setAccessLevel({ accessLevel: 'TRUSTED_CONTEXTS' });
    const { device } = await readStorage();
    if (device) {
      const alarm = await browser.alarms.get(intervalAlarm);
      await schedule(alarm?.periodInMinutes ?? 15);
    }
  }

  browser.notifications.onClicked.addListener((id) => {
    if (id.startsWith('due-') || id.startsWith('new-')) void browser.tabs.create({ url: webOrigin + '/dashboard' });
    else if (id === loginNotice) void browser.tabs.create({ url: coursesOrigin + '/login/index.php' });
    else return;
    void browser.notifications.clear(id);
  });

  const ready = setup();
  browser.runtime.onStartup.addListener(() => { void ready.then(() => sync('startup')); });
  browser.runtime.onInstalled.addListener(() => { void ready.then(() => sync('install')); });
  browser.alarms.onAlarm.addListener(({ name }) => {
    if (name === intervalAlarm || name === retryAlarm) void ready.then(() => sync(name));
    if (name === remindAlarm) void ready.then(remind);
  });

  browser.runtime.onMessage.addListener((message, sender, respond) => {
    if (sender.id !== browser.runtime.id || !message || typeof message !== 'object') return false;
    if (message.type === 'web' && sender.url?.startsWith(webOrigin + '/')) {
      void ready.then(webVisit);
      return false;
    }
    if (message.type === 'visit' && sender.url?.startsWith(coursesOrigin + '/')) {
      void ready.then(() => sync('visit'));
      return false;
    }
    if (sender.url !== browser.runtime.getURL('/popup.html')) return false;

    async function act() {
      await ready;
      if (message.type === 'state') {
        const { device, sync: state } = await readStorage();
        return { ok: true, configured, connected: Boolean(device), state };
      }
      if (message.type === 'pair') {
        if ((await readStorage()).device || running) return { ok: false };
        const code = pairingCode.safeParse(message.code);
        if (!code.success) return { ok: false };
        const device = pairedDevice.parse(await rpc('redeem_extension_pairing', {
          p_code: code.data, p_label: 'Chrome / Brave',
        }));
        await browser.storage.local.set({ device, sync: { status: 'waiting' } });
        await schedule(15);
        void sync('pair');
        return { ok: true };
      }
      if (message.type === 'sync') {
        void sync('manual');
        return { ok: true };
      }
      if (message.type === 'disconnect') {
        const { device } = await readStorage();
        if (device) await rpc('disconnect_current_extension', { p_token: device.token });
        await disconnect();
        return { ok: true };
      }
      return { ok: false };
    }

    void act().then(respond, () => respond({ ok: false }));
    return true;
  });
});
