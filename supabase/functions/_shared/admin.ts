import { createClient } from 'npm:@supabase/supabase-js@2.119.2';

export function admin() {
  const url = Deno.env.get('SUPABASE_URL');
  const currentKeys = Deno.env.get('SUPABASE_SECRET_KEYS');
  const key = Deno.env.get('SUPABASE_SERVICE_ROLE_KEY') || (currentKeys ? JSON.parse(currentKeys).default : '');
  if (!url || typeof key !== 'string' || !key) throw new Error('Missing server configuration');
  return createClient(url, key, { auth: { persistSession: false, autoRefreshToken: false } });
}
