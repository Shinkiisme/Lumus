begin;

create schema if not exists extensions;
create extension if not exists pgcrypto with schema extensions;

create table public.user_settings (
  user_id uuid primary key default auth.uid() references auth.users on delete cascade,
  theme text not null default 'system' check (theme in ('system', 'light', 'dark')),
  language text not null default 'vi' check (language in ('vi', 'en')),
  timezone text not null default 'Asia/Ho_Chi_Minh' check (length(timezone) between 1 and 80),
  sync_interval integer not null default 15 check (sync_interval in (15, 30, 60)),
  reminders_enabled boolean not null default false,
  reminder_hours smallint[] not null default array[24, 6, 1]::smallint[]
    check (cardinality(reminder_hours) between 1 and 8 and reminder_hours <@ array[1, 2, 3, 4, 6, 12, 24, 48]::smallint[])
);

create table public.extension_devices (
  id uuid primary key default gen_random_uuid(),
  user_id uuid not null references auth.users on delete cascade,
  label text not null check (length(btrim(label)) between 1 and 60),
  token_hash bytea not null unique,
  created_at timestamptz not null default now(),
  last_seen_at timestamptz
);
create index extension_devices_user on public.extension_devices (user_id);

create table public.extension_pairings (
  code_hash bytea primary key,
  user_id uuid not null unique references auth.users on delete cascade,
  expires_at timestamptz not null
);

create table public.sync_state (
  user_id uuid primary key references auth.users on delete cascade,
  status text not null default 'waiting'
    check (status in ('waiting', 'syncing', 'connected', 'scoped', 'partial', 'login_required', 'account_mismatch', 'failed')),
  last_attempt_at timestamptz,
  last_success_at timestamptz,
  active_run uuid,
  active_device uuid references public.extension_devices on delete set null,
  finished_run uuid,
  binding_salt text not null default encode(extensions.gen_random_bytes(32), 'hex'),
  moodle_account_hash text
);

create table public.deadlines (
  user_id uuid not null references auth.users on delete cascade,
  external_id text not null check (external_id ~ '^assign:[1-9][0-9]{0,14}$'),
  course_id bigint not null check (course_id > 0),
  course_name text not null check (length(btrim(course_name)) between 1 and 500),
  title text not null check (length(btrim(title)) between 1 and 500),
  due_at timestamptz not null,
  source_url text generated always as
    ('https://courses.fit.hcmus.edu.vn/mod/assign/view.php?id=' || split_part(external_id, ':', 2)) stored,
  activity_type text generated always as ('assign'::text) stored,
  completion_state text not null check (completion_state in ('not_submitted', 'draft', 'reopened', 'unknown')),
  last_synced_at timestamptz not null,
  primary key (user_id, external_id)
);
create index deadlines_by_due on public.deadlines (user_id, due_at);

alter table public.user_settings enable row level security;
alter table public.extension_devices enable row level security;
alter table public.extension_pairings enable row level security;
alter table public.sync_state enable row level security;
alter table public.deadlines enable row level security;

revoke all on public.user_settings, public.extension_devices, public.extension_pairings,
  public.sync_state, public.deadlines from public, anon, authenticated;
grant select, insert, update on public.user_settings to authenticated;
grant select (id, user_id, label, created_at, last_seen_at), delete on public.extension_devices to authenticated;
grant select (user_id, status, last_attempt_at, last_success_at) on public.sync_state to authenticated;
grant select on public.deadlines to authenticated;

create policy settings_owner on public.user_settings to authenticated
  using ((select auth.uid()) = user_id) with check ((select auth.uid()) = user_id);
create policy devices_read on public.extension_devices for select to authenticated
  using ((select auth.uid()) = user_id);
create policy devices_revoke on public.extension_devices for delete to authenticated
  using ((select auth.uid()) = user_id);
create policy sync_read on public.sync_state for select to authenticated
  using ((select auth.uid()) = user_id);
create policy deadlines_read on public.deadlines for select to authenticated
  using ((select auth.uid()) = user_id);

create function public.create_extension_pairing() returns text
language plpgsql security definer set search_path = '' as $$
declare
  owner_id uuid := auth.uid();
  code text := encode(extensions.gen_random_bytes(16), 'hex');
begin
  if owner_id is null then raise exception 'Sign in to pair' using errcode = '42501'; end if;
  perform 1 from auth.users where id = owner_id for update;
  insert into public.extension_pairings (code_hash, user_id, expires_at)
  values (extensions.digest(code, 'sha256'), owner_id, now() + interval '10 minutes')
  on conflict (user_id) do update set code_hash = excluded.code_hash, expires_at = excluded.expires_at;
  return code;
end;
$$;

create function public.redeem_extension_pairing(p_code text, p_label text)
returns jsonb language plpgsql security definer set search_path = '' as $$
declare
  owner_id uuid;
  token text := encode(extensions.gen_random_bytes(32), 'hex');
  device uuid;
begin
  if p_code is null or p_code !~ '^[a-f0-9]{32}$'
    or p_label is null or length(btrim(p_label)) not between 1 and 60 then
    raise exception 'Invalid pairing' using errcode = '22023';
  end if;
  select user_id into owner_id from public.extension_pairings
    where code_hash = extensions.digest(p_code, 'sha256') and expires_at > now();
  if owner_id is null then raise exception 'Invalid or expired pairing' using errcode = '22023'; end if;
  perform 1 from auth.users where id = owner_id for update;
  delete from public.extension_pairings
    where code_hash = extensions.digest(p_code, 'sha256') and expires_at > now()
    returning user_id into owner_id;
  if owner_id is null then raise exception 'Invalid or expired pairing' using errcode = '22023'; end if;

  insert into public.extension_devices (user_id, token_hash, label)
    values (owner_id, extensions.digest(token, 'sha256'), btrim(p_label)) returning id into device;
  insert into public.sync_state (user_id) values (owner_id) on conflict (user_id) do nothing;
  return jsonb_build_object('token', token, 'device_id', device);
end;
$$;

create function public.begin_assignment_sync(p_token text)
returns jsonb language plpgsql security definer set search_path = '' as $$
declare
  device public.extension_devices%rowtype;
  state public.sync_state%rowtype;
  run_id uuid := gen_random_uuid();
  interval_minutes integer;
  watch jsonb;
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
    'binding_salt', state.binding_salt, 'interval_minutes', interval_minutes);
end;
$$;

create function public.finish_assignment_sync(
  p_token text,
  p_run_id uuid,
  p_status text,
  p_account_hash text,
  p_active jsonb,
  p_completed text[]
) returns jsonb language plpgsql security definer set search_path = '' as $$
declare
  device public.extension_devices%rowtype;
  state public.sync_state%rowtype;
  item jsonb;
begin
  if p_token is null or p_token !~ '^[a-f0-9]{64}$' then return jsonb_build_object('status', 'revoked'); end if;
  select * into device from public.extension_devices
    where token_hash = extensions.digest(p_token, 'sha256') for update;
  if not found then return jsonb_build_object('status', 'revoked'); end if;

  select * into strict state from public.sync_state where user_id = device.user_id for update;
  if p_run_id is null then raise exception 'Missing run ID' using errcode = '22023'; end if;
  if state.finished_run = p_run_id and state.active_run is null then
    return jsonb_build_object('status', state.status, 'repeated', true);
  end if;
  if state.active_run is distinct from p_run_id or state.active_device is distinct from device.id then
    return jsonb_build_object('status', 'obsolete');
  end if;
  if p_status is null or p_status not in ('connected', 'scoped', 'partial', 'login_required', 'failed') then
    raise exception 'Invalid sync status' using errcode = '22023';
  end if;
  if p_status in ('connected', 'scoped', 'partial') then
    if p_account_hash is null or p_account_hash !~ '^[a-f0-9]{64}$' then
      raise exception 'Invalid account binding' using errcode = '22023';
    end if;
    if state.moodle_account_hash is not null and state.moodle_account_hash <> p_account_hash then
      p_status := 'account_mismatch';
    end if;
  end if;

  if p_status in ('connected', 'scoped') or (p_status = 'partial' and state.moodle_account_hash is not null) then
    if jsonb_typeof(p_active) is distinct from 'array' or jsonb_array_length(p_active) > 100
      or p_completed is null or cardinality(p_completed) > 100 then
      raise exception 'Invalid synchronization payload' using errcode = '22023';
    end if;
    if exists (
      select 1 from unnest(p_completed) as ids(id) where id is null or id !~ '^assign:[1-9][0-9]{0,14}$'
    ) then raise exception 'Invalid explicit completion ID' using errcode = '22023'; end if;
    for item in select value from jsonb_array_elements(p_active) loop
      if jsonb_typeof(item) <> 'object'
        or (item->>'external_id' ~ '^assign:[1-9][0-9]{0,14}$') is not true
        or (item->>'course_id' ~ '^[1-9][0-9]{0,14}$') is not true
        or (length(btrim(item->>'course_name')) between 1 and 500) is not true
        or (length(btrim(item->>'title')) between 1 and 500) is not true
        or (item->>'due_at' ~ '^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}([.][0-9]{1,3})?Z$') is not true
        or (item->>'completion_state' in ('not_submitted', 'draft', 'reopened', 'unknown')) is not true
        or item->>'external_id' = any (p_completed) then
        raise exception 'Invalid assignment record' using errcode = '22023';
      end if;
    end loop;

    insert into public.deadlines (user_id, external_id, course_id, course_name, title, due_at, completion_state, last_synced_at)
      select device.user_id, x.external_id, x.course_id, btrim(x.course_name), btrim(x.title), x.due_at, x.completion_state, now()
      from jsonb_to_recordset(p_active) as x(external_id text, course_id bigint, course_name text, title text, due_at timestamptz, completion_state text)
      on conflict (user_id, external_id) do update set course_id = excluded.course_id, course_name = excluded.course_name,
        title = excluded.title, due_at = excluded.due_at, completion_state = excluded.completion_state, last_synced_at = excluded.last_synced_at;
    if p_status in ('connected', 'scoped') then
      delete from public.deadlines where user_id = device.user_id and external_id = any(p_completed);
    end if;
  end if;

  update public.sync_state set
    status = p_status,
    last_success_at = case when p_status = 'connected' then now() else last_success_at end,
    moodle_account_hash = case when p_status in ('connected', 'scoped') then p_account_hash else moodle_account_hash end,
    active_run = null, active_device = null, finished_run = p_run_id
    where user_id = device.user_id;
  return jsonb_build_object('status', p_status);
end;
$$;

create function public.disconnect_current_extension(p_token text) returns boolean
language sql security definer set search_path = '' as $$
  with removed as (
    delete from public.extension_devices
      where p_token ~ '^[a-f0-9]{64}$' and token_hash = extensions.digest(p_token, 'sha256')
      returning id
  )
  select exists (select from removed);
$$;

create function public.reset_courses_binding() returns boolean
language plpgsql security definer set search_path = '' as $$
declare
  owner_id uuid := auth.uid();
begin
  if owner_id is null then return false; end if;
  perform 1 from auth.users where id = owner_id for update;
  if exists (select from public.extension_devices where user_id = owner_id) then return false; end if;
  delete from public.extension_pairings where user_id = owner_id;
  delete from public.deadlines where user_id = owner_id;
  delete from public.sync_state where user_id = owner_id;
  return true;
end;
$$;

revoke all on function public.create_extension_pairing() from public, anon, authenticated;
revoke all on function public.redeem_extension_pairing(text, text) from public, anon, authenticated;
revoke all on function public.begin_assignment_sync(text) from public, anon, authenticated;
revoke all on function public.finish_assignment_sync(text, uuid, text, text, jsonb, text[]) from public, anon, authenticated;
revoke all on function public.disconnect_current_extension(text) from public, anon, authenticated;
revoke all on function public.reset_courses_binding() from public, anon, authenticated;
grant execute on function public.create_extension_pairing() to authenticated;
grant execute on function public.redeem_extension_pairing(text, text) to anon;
grant execute on function public.begin_assignment_sync(text) to anon;
grant execute on function public.finish_assignment_sync(text, uuid, text, text, jsonb, text[]) to anon;
grant execute on function public.disconnect_current_extension(text) to anon;
grant execute on function public.reset_courses_binding() to authenticated;

commit;
