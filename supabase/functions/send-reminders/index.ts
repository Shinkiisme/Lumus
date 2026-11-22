import webpush from 'npm:web-push@3.6.7';
import { timingSafeEqual } from 'node:crypto';
import { admin } from '../_shared/admin.ts';

type Reminder = {
  id: string; external_id: string; due_at: string; attempt: number; endpoint: string;
  p256dh: string; auth_key: string; language: 'vi' | 'en';
};

function mayPost(endpoint: string) {
  const url = new URL(endpoint);
  return url.protocol === 'https:' && !url.port && !url.username && !url.password && !url.hash &&
    (['fcm.googleapis.com', 'updates.push.services.mozilla.com'].includes(url.hostname) ||
      /^[a-z0-9.-]+\.push\.apple\.com$/.test(url.hostname));
}

function allowed(request: Request) {
  const expected = Deno.env.get('COURSEFLOW_CRON_SECRET');
  const value = request.headers.get('x-courseflow-job-key');
  if (!expected || !value) return false;
  const encoder = new TextEncoder();
  const a = encoder.encode(expected);
  const b = encoder.encode(value);
  return a.length === b.length && timingSafeEqual(a, b);
}

Deno.serve(async (request) => {
  if (request.method !== 'POST') return new Response(null, { status: 405 });
  if (!allowed(request)) return new Response(null, { status: 401 });
  const publicKey = Deno.env.get('VAPID_PUBLIC_KEY');
  const privateKey = Deno.env.get('VAPID_PRIVATE_KEY');
  const subject = Deno.env.get('VAPID_SUBJECT');
  if (!publicKey || !privateKey || !subject) return new Response(null, { status: 503 });

  try {
    const client = admin();
    const { data, error } = await client.rpc('claim_reminders');
    if (error) return new Response(null, { status: 500 });
    const reminders = (data ?? []) as Reminder[];
    let next = 0;
    let sent = 0;
    let databaseFailures = 0;
    async function deliver() {
      while (next < reminders.length) {
        const row = reminders[next++];
        let outcome = 'failed';
        if (mayPost(row.endpoint)) {
          const attempt = { p_id: row.id, p_attempt: row.attempt };
          const { data: send, error: confirmError } = await client.rpc('can_send_reminder', attempt);
          if (confirmError) {
            databaseFailures++;
            outcome = 'retry';
          }
          if (send && !confirmError) {
            const body = row.language === 'en'
              ? 'You have an assignment due soon.'
              : 'Bạn có bài tập sắp đến hạn nộp.';
            const payload = JSON.stringify({
              title: 'CourseFlow', body, assignment: row.external_id, tag: row.id,
            });
            try {
              await webpush.sendNotification(
                { endpoint: row.endpoint, keys: { p256dh: row.p256dh, auth: row.auth_key } }, payload,
                { TTL: Math.max(1, Math.min(3600, Math.floor((Date.parse(row.due_at) - Date.now()) / 1000))),
                  timeout: 5000, vapidDetails: { subject, publicKey, privateKey } },
              );
              sent++;
              outcome = 'sent';
            } catch (error) {
              const status = (error as { statusCode?: number }).statusCode;
              if (status === 404 || status === 410) outcome = 'invalid';
              if (!status || status === 429 || status >= 500) outcome = 'retry';
            }
          }
        }
        const result = await client.rpc('finish_reminder', { p_id: row.id, p_attempt: row.attempt, p_outcome: outcome });
        if (result.error) databaseFailures++;
      }
    }
    await Promise.all([deliver(), deliver(), deliver(), deliver()]);
    return Response.json({ claimed: reminders.length, sent, databaseFailures }, { status: databaseFailures ? 500 : 200 });
  } catch {
    return new Response(null, { status: 500 });
  }
});
