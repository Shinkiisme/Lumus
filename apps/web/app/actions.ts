'use server';

import { revalidatePath } from 'next/cache';
import { cookies } from 'next/headers';
import { redirect } from 'next/navigation';
import { z } from 'zod';
import { siteUrl } from '../lib/config';
import { serverSupabase } from '../lib/supabase';
import { reminderOptions } from '../lib/types';

export async function signIn() {
  const supabase = await serverSupabase();
  if (!supabase) redirect('/?auth=setup');
  const { data: { user } } = await supabase.auth.getUser();
  if (user) redirect('/dashboard');
  const { data, error } = await supabase.auth.signInWithOAuth({
    provider: 'google',
    options: { redirectTo: siteUrl + '/auth/callback' },
  });
  if (error || !data.url) redirect('/?auth=error');
  redirect(data.url);
}

export async function signOut() {
  const supabase = await serverSupabase();
  await supabase?.auth.signOut();
  redirect('/');
}

async function ownSession() {
  const supabase = await serverSupabase();
  if (!supabase) return null;
  const { data: { user } } = await supabase.auth.getUser();
  return user ? { supabase, user } : null;
}

export async function mintPairing() {
  const session = await ownSession();
  if (!session) return { ok: false } as const;
  const { data, error } = await session.supabase.rpc('create_extension_pairing');
  return !error && typeof data === 'string' ? { ok: true, code: data } as const : { ok: false } as const;
}

export async function revokeDevice(id: string) {
  const session = await ownSession();
  if (!session || !z.uuid().safeParse(id).success) return false;
  const { error } = await session.supabase.from('extension_devices').delete().eq('id', id);
  if (!error) revalidatePath('/dashboard');
  return !error;
}

export async function resetCourses() {
  const session = await ownSession();
  if (!session) return false;
  const { data, error } = await session.supabase.rpc('reset_courses_binding');
  if (error || !data) return false;
  revalidatePath('/dashboard');
  return true;
}

const deadlineIds = z.array(z.string().regex(/^assign:[1-9][0-9]{0,14}$/)).min(1).max(1000);

export async function dismissDeadlines(ids: unknown) {
  const selected = deadlineIds.safeParse(ids);
  if (!selected.success) return false;
  const session = await ownSession();
  if (!session) return false;
  const { data, error } = await session.supabase.rpc('dismiss_deadlines', { p_ids: [...new Set(selected.data)] });
  if (error || typeof data !== 'number') return false;
  revalidatePath('/dashboard');
  return data;
}

const settingsSchema = z.object({
  theme: z.enum(['system', 'light', 'dark']),
  language: z.enum(['vi', 'en']),
  timezone: z.string().min(1).max(80).refine((value) => {
    try { new Intl.DateTimeFormat('en', { timeZone: value }); return true; } catch { return false; }
  }),
  sync_interval: z.coerce.number().refine((value) => [15, 30, 60].includes(value)),
  reminders_enabled: z.boolean(),
  reminder_hours: z.array(z.coerce.number().refine((value) => reminderOptions.some((hour) => hour === value))).min(1).max(8),
});
const displaySettings = settingsSchema.pick({ theme: true, language: true, timezone: true, sync_interval: true });
const reminderSettings = settingsSchema.pick({ reminders_enabled: true, reminder_hours: true });

export async function saveSettings(form: FormData) {
  const session = await ownSession();
  if (!session) return false;
  const values = {
    theme: form.get('theme'), language: form.get('language'), timezone: form.get('timezone'),
    sync_interval: form.get('sync_interval'), reminders_enabled: form.get('reminders_enabled') === 'on',
    reminder_hours: [...new Set(form.getAll('reminder_hours'))],
  };
  const section = form.get('section');
  const schema = section === 'display' ? displaySettings : section === 'reminders' ? reminderSettings : settingsSchema;
  const settings = schema.safeParse(values);
  if (!settings.success) return false;
  const { error } = await session.supabase.from('user_settings').upsert({
    user_id: session.user.id, ...settings.data,
  }, { onConflict: 'user_id', defaultToNull: false });
  if (error) return false;
  if ('theme' in settings.data) {
    const jar = await cookies();
    const options = { sameSite: 'lax' as const, secure: process.env.NODE_ENV === 'production' && siteUrl.startsWith('https:'), path: '/' };
    jar.set('cf-theme', settings.data.theme, options);
    jar.set('cf-language', settings.data.language, options);
    revalidatePath('/', 'layout');
  } else {
    revalidatePath('/dashboard');
  }
  return true;
}

export async function deleteAccount() {
  const session = await ownSession();
  if (!session) return false;
  const { error } = await session.supabase.functions.invoke('delete-account', { body: {} });
  if (error) return false;
  await session.supabase.auth.signOut({ scope: 'local' });
  redirect('/');
}

const subscriptionSchema = z.object({
  endpoint: z.url({ protocol: /^https$/ }).max(2048),
  keys: z.object({ p256dh: z.string().regex(/^[A-Za-z0-9_-]{80,120}$/), auth: z.string().regex(/^[A-Za-z0-9_-]{20,30}$/) }),
});

export async function savePushSubscription(value: unknown) {
  const session = await ownSession();
  const subscription = subscriptionSchema.safeParse(value);
  if (!session || !subscription.success) return false;
  const { endpoint, keys } = subscription.data;
  const { error } = await session.supabase.from('push_subscriptions').upsert({
    user_id: session.user.id, endpoint, p256dh: keys.p256dh, auth_key: keys.auth,
  }, { onConflict: 'user_id,endpoint' });
  return !error;
}

export async function removePushSubscription(endpoint: string) {
  if (typeof endpoint !== 'string' || endpoint.length > 2048) return false;
  const session = await ownSession();
  if (!session) return false;
  const { error } = await session.supabase.from('push_subscriptions').delete().eq('endpoint', endpoint);
  return !error;
}
