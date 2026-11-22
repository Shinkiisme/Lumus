import { createHmac } from 'node:crypto';
import { createServer } from 'node:http';

const user = {
  id: '60be4933-6764-4200-82fc-ed665c864598', aud: 'authenticated', role: 'authenticated',
  email: 'pilot@example.test', app_metadata: {}, user_metadata: {}, created_at: new Date().toISOString(),
};
const today = new Date();
const timestamp = today.toISOString();
const displaySettings = {
  theme: 'light', language: 'vi', timezone: 'Asia/Ho_Chi_Minh', sync_interval: 15,
  reminders_enabled: false, reminder_hours: [24, 6, 1],
};
const sample = Array.from({ length: 36 }, (_, index) => ({
  external_id: 'assign:' + (index + 1),
  title: 'Bài nộp số ' + (index + 1) + (index === 0 ? ' có tiêu đề rất dài để kiểm tra không tràn giao diện' : ''),
  course_name: 'Môn học có tên dài ' + (index % 5 + 1),
  course_id: index % 5 + 1,
  completion_state: 'not_submitted',
  source_url: 'https://courses.fit.hcmus.edu.vn/mod/assign/view.php?id=' + (index + 1),
  due_at: timestamp, last_synced_at: timestamp,
}));
const encode = (value) => Buffer.from(JSON.stringify(value)).toString('base64url');
const now = Math.floor(Date.now() / 1000);
const input = encode({ alg: 'HS256', typ: 'JWT' }) + '.' + encode({
  sub: user.id, aud: 'authenticated', iat: now, exp: now + 3600, role: 'authenticated',
});
const token = input + '.' + createHmac('sha256', 'courseflow-local-fixture').update(input).digest('base64url');
const cookie = 'base64-' + encode({
  access_token: token, refresh_token: 'fixture', expires_at: now + 3600, expires_in: 3600,
  token_type: 'bearer', user,
});

let deadlines = sample;
let settings = { ...displaySettings };
let lastRemoved = [];

function json(response, data, status = 200) {
  response.writeHead(status, { 'Content-Type': 'application/json' }).end(JSON.stringify(data));
}

async function body(request) {
  const parts = [];
  for await (const part of request) parts.push(part);
  return JSON.parse(Buffer.concat(parts).toString());
}

createServer(async (request, response) => {
  const path = request.url?.split('?')[0];
  if (path === '/fixture/session') {
    deadlines = sample;
    settings = { ...displaySettings };
    lastRemoved = [];
    return json(response, cookie);
  }
  if (path === '/fixture/removed') return json(response, lastRemoved);
  if (path === '/fixture/settings') return json(response, settings);
  if (path === '/auth/v1/user') return json(response, user);
  if (path === '/rest/v1/deadlines') return json(response, deadlines);
  if (path === '/rest/v1/sync_state') return json(response, [
    { status: 'connected', last_attempt_at: timestamp, last_success_at: timestamp },
  ]);
  if (path === '/rest/v1/extension_devices') return json(response, Array.from({ length: 8 }, (_, index) => ({
    id: 'fixture-device-' + index, label: 'Chrome / Brave ' + (index + 1), created_at: timestamp, last_seen_at: timestamp,
  })));
  if (path === '/rest/v1/user_settings' && request.method === 'POST') {
    settings = { ...settings, ...await body(request) };
    return json(response, [], 201);
  }
  if (path === '/rest/v1/user_settings') return json(response, [settings]);
  if (path === '/rest/v1/rpc/dismiss_deadlines' && request.method === 'POST') {
    const { p_ids: ids } = await body(request);
    lastRemoved = ids;
    const before = deadlines.length;
    deadlines = deadlines.filter((deadline) => !ids.includes(deadline.external_id));
    return json(response, before - deadlines.length);
  }
  return json(response, {}, 404);
}).listen(3211, '127.0.0.1');
