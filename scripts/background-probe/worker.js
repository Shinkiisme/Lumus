const origin = 'https://courses.fit.hcmus.edu.vn';
const timelineMethod = 'core_calendar_get_action_events_by_timesort';
let pendingCheck;

function request(path, options = {}) {
  return fetch(new URL(path, origin), {
    ...options,
    credentials: 'include',
    redirect: 'manual',
    cache: 'no-store',
    signal: AbortSignal.timeout(8000),
  });
}

async function checkBackground() {
  const tabs = await chrome.tabs.query({ url: origin + '/*' });
  const report = { coursesTabsOpen: tabs.length };
  if (tabs.length !== 0) return { ...report, status: 'close-courses-tabs-and-retry' };

  let stage = 'dashboard';
  try {
    const dashboard = await request('/my/');
    if (dashboard.type === 'opaqueredirect' || dashboard.status === 401) {
      return { ...report, status: 'login-required' };
    }
    if (!dashboard.ok) return { ...report, status: 'dashboard-http-error', http: dashboard.status };
    const html = await dashboard.text();
    const config = /\bM\.cfg\s*=\s*(\{[^\r\n]+?\});/.exec(html);
    if (!config) return { ...report, status: 'dashboard-config-unavailable' };
    const key = JSON.parse(config[1]).sesskey;
    if (typeof key !== 'string' || !key) return { ...report, status: 'session-key-unavailable' };

    stage = 'timeline';
    const path = '/lib/ajax/service.php?' + new URLSearchParams({
      sesskey: key,
      info: timelineMethod,
      nosessionupdate: 'true',
    });
    const timeline = await request(path, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify([{
        index: 0,
        methodname: timelineMethod,
        args: {
          timesortfrom: Math.floor(Date.now() / 1000) - 30 * 86400,
          limitnum: 2,
          limittononsuspendedevents: true,
        },
      }]),
    });
    if (!timeline.ok) return { ...report, status: 'timeline-http-error', http: timeline.status };
    const [result] = await timeline.json();
    const error = result?.exception?.errorcode;
    if (['servicerequireslogin', 'invalidsesskey'].includes(error)) {
      return { ...report, status: 'login-required' };
    }
    if (result?.error !== false || !Array.isArray(result.data?.events)) {
      return { ...report, status: 'timeline-response-unavailable' };
    }
    return { ...report, status: 'ok', sampledTimelineEvents: result.data.events.length };
  } catch {
    return { ...report, status: 'request-or-response-error', stage };
  }
}

chrome.runtime.onMessage.addListener((message, sender, reply) => {
  if (sender.id !== chrome.runtime.id || sender.url !== chrome.runtime.getURL('popup.html') ||
      message?.type !== 'check-background') return false;

  pendingCheck ??= checkBackground().catch(() => ({ status: 'probe-unavailable' })).finally(() => {
    pendingCheck = undefined;
  });
  pendingCheck.then(reply);
  return true;
});
