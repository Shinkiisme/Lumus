begin;

create or replace function public.begin_assignment_sync(p_token text)
returns jsonb language plpgsql security definer set search_path = '' as $$
declare
  device public.extension_devices%rowtype;
  state public.sync_state%rowtype;
  run_id uuid := gen_random_uuid();
  interval_minutes integer;
  watch jsonb;
  prefs public.user_settings%rowtype;
begin
  if p_token is null or p_token !~ '^[a-f0-9]{64}$' then
    return jsonb_build_object('status', 'revoked');
  end if;
  select * into device from public.extension_devices
    where token_hash = extensions.digest(p_token, 'sha256') for update;
  if not found then return jsonb_build_object('status', 'revoked'); end if;

  select * into strict state from public.sync_state where user_id = device.user_id for update;
  select sync_interval into interval_minutes from public.user_settings where user_id = device.user_id;
  interval_minutes := coalesce(interval_minutes, 15);
  select * into prefs from public.user_settings where user_id = device.user_id;
  if (state.active_run is not null and state.last_attempt_at > now() - interval '3 minutes')
      or state.last_attempt_at > now() - interval '1 minute' then
    return jsonb_build_object('status', 'busy', 'interval_minutes', interval_minutes);
  end if;

  select coalesce(jsonb_agg(w.external_id), '[]'::jsonb) into watch from (
    select external_id from public.deadlines
    where user_id = device.user_id order by due_at >= now() desc, last_synced_at, due_at limit 64
  ) w;
  update public.sync_state set status = 'syncing', last_attempt_at = now(),
    active_run = run_id, active_device = device.id where user_id = device.user_id;
  update public.extension_devices set last_seen_at = now() where id = device.id;
  return jsonb_build_object('status', 'started', 'run_id', run_id, 'watch', watch,
    'binding_salt', state.binding_salt, 'interval_minutes', interval_minutes,
    'reminders', jsonb_build_object('enabled', coalesce(prefs.reminders_enabled, false),
      'hours', to_jsonb(coalesce(prefs.reminder_hours, array[24, 6, 1]::smallint[]))));
end;
$$;

commit;
