import { z } from 'zod';

const url = import.meta.env.WXT_SUPABASE_URL;
const key = import.meta.env.WXT_SUPABASE_PUBLISHABLE_KEY;
export const webUrl = import.meta.env.WXT_COURSEFLOW_URL || 'http://localhost:3000';
export const configured = Boolean(url && key && /^sb_publishable_[A-Za-z0-9_-]+$/.test(key));

export const pairingCode = z.string().trim().toLowerCase().regex(/^[a-f0-9]{32}$/);
export const pairedDevice = z.object({
  token: z.string().regex(/^[a-f0-9]{64}$/),
  device_id: z.uuid(),
});
export type PairedDevice = z.infer<typeof pairedDevice>;

const interval = z.union([z.literal(15), z.literal(30), z.literal(60)]).optional();
export const syncStart = z.discriminatedUnion('status', [
  z.object({ status: z.literal('started'), run_id: z.uuid(), interval_minutes: interval,
    watch: z.array(z.string().regex(/^assign:[1-9][0-9]{0,14}$/)),
    binding_salt: z.string().regex(/^[a-f0-9]{64}$/),
    reminders: z.object({ enabled: z.boolean(), hours: z.array(z.number().int().positive().max(48)).max(8) }).optional() }),
  z.object({ status: z.literal('busy'), interval_minutes: interval }),
  z.object({ status: z.literal('revoked') }),
]);

export const syncFinish = z.object({ status: z.enum([
  'connected', 'scoped', 'partial', 'login_required', 'failed', 'revoked', 'obsolete', 'account_mismatch',
]) });

type FunctionName = 'redeem_extension_pairing' | 'begin_assignment_sync' |
  'finish_assignment_sync' | 'disconnect_current_extension';

export async function rpc(name: FunctionName, payload: object): Promise<unknown> {
  if (!configured) throw new Error('CourseFlow configuration unavailable');
  const response = await fetch(new URL('/rest/v1/rpc/' + name, url), {
    method: 'POST',
    headers: { apikey: key, 'content-type': 'application/json' },
    body: JSON.stringify(payload),
    redirect: 'error',
    cache: 'no-store',
    signal: AbortSignal.timeout(8000),
  });
  if (!response.ok) throw new Error('CourseFlow connection failed');
  return response.json();
}
