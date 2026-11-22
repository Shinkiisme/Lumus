begin;

create table public.push_subscriptions (
  id uuid primary key default gen_random_uuid(),
  user_id uuid not null references auth.users on delete cascade,
  endpoint text not null unique check (
    length(endpoint) <= 2048 and endpoint ~ '^https://(fcm[.]googleapis[.]com|updates[.]push[.]services[.]mozilla[.]com|([a-z0-9-]+[.])*push[.]apple[.]com)/[^[:space:]#]+$'
  ),
  p256dh text not null check (p256dh ~ '^[A-Za-z0-9_-]{80,120}$'),
  auth_key text not null check (auth_key ~ '^[A-Za-z0-9_-]{20,30}$'),
  unique (user_id, endpoint)
);

create table public.notification_deliveries (
  id uuid primary key default gen_random_uuid(),
  user_id uuid not null,
  external_id text not null,
  subscription_id uuid not null references public.push_subscriptions on delete cascade,
  due_at timestamptz not null,
  hours_before smallint not null,
  status text not null default 'pending' check (status in ('pending', 'sending', 'sent', 'failed')),
  attempts smallint not null default 0,
  next_attempt_at timestamptz not null default now(),
  unique (user_id, external_id, subscription_id, due_at, hours_before),
  foreign key (user_id, external_id) references public.deadlines on delete cascade
);

create index deliveries_by_subscription on public.notification_deliveries (subscription_id);
create index deliveries_pending on public.notification_deliveries (next_attempt_at) where status in ('pending', 'sending');
create index deadline_reminders_due on public.deadlines (due_at) where completion_state <> 'unknown';

alter table public.push_subscriptions enable row level security;
alter table public.notification_deliveries enable row level security;
revoke all on public.push_subscriptions, public.notification_deliveries from public, anon, authenticated;
grant select, insert, update, delete on public.push_subscriptions to authenticated;
create policy push_owner on public.push_subscriptions to authenticated
  using ((select auth.uid()) = user_id) with check ((select auth.uid()) = user_id);

create function public.claim_reminders()
returns table (
  id uuid, external_id text, due_at timestamptz, attempt smallint, endpoint text,
  p256dh text, auth_key text, language text
) language plpgsql security definer set search_path = '' as $$
begin
  delete from public.notification_deliveries n where n.due_at < now() - interval '2 days';
  insert into public.notification_deliveries (user_id, external_id, subscription_id, due_at, hours_before)
    select d.user_id, d.external_id, p.id, d.due_at, h.value
      from public.deadlines d
      join public.user_settings u on u.user_id = d.user_id and u.reminders_enabled
      join public.sync_state s on s.user_id = d.user_id and s.status = 'connected'
      join public.push_subscriptions p on p.user_id = d.user_id
      cross join lateral unnest(u.reminder_hours) h(value)
      where d.due_at > now() and d.due_at <= now() + interval '48 hours' and d.completion_state <> 'unknown'
        and least(d.last_synced_at, s.last_success_at) >= now() - make_interval(mins => u.sync_interval * 2 + 5)
        and d.due_at - make_interval(hours => h.value) between now() - interval '10 minutes' and now()
        and not exists (
          select from public.notification_deliveries prior
          where prior.user_id = d.user_id and prior.external_id = d.external_id and prior.subscription_id = p.id
            and prior.due_at = d.due_at and prior.hours_before = h.value
        )
      order by d.due_at, p.id
      limit 180
      on conflict do nothing;

  return query
    with ready as (
      select n.id
      from public.notification_deliveries n
      join public.deadlines d on d.user_id = n.user_id and d.external_id = n.external_id and d.due_at = n.due_at
      join public.sync_state s on s.user_id = d.user_id and s.status = 'connected'
      join public.user_settings u on u.user_id = d.user_id and u.reminders_enabled
      where n.status in ('pending', 'sending') and n.attempts < 3
        and n.next_attempt_at <= now() and n.due_at > now()
        and n.hours_before = any(u.reminder_hours) and d.completion_state <> 'unknown'
        and least(d.last_synced_at, s.last_success_at) >= now() - make_interval(mins => u.sync_interval * 2 + 5)
      order by n.next_attempt_at
      limit 30 for update of n skip locked
    ), taken as (
      update public.notification_deliveries n set status = 'sending', attempts = n.attempts + 1,
        next_attempt_at = now() + interval '3 minutes'
      from ready where n.id = ready.id returning n.*
    )
    select n.id, n.external_id, n.due_at, n.attempts, p.endpoint, p.p256dh, p.auth_key, u.language
    from taken n
    join public.push_subscriptions p on p.id = n.subscription_id
    join public.deadlines d on d.user_id = n.user_id and d.external_id = n.external_id
    join public.user_settings u on u.user_id = n.user_id;
end;
$$;

create function public.can_send_reminder(p_id uuid, p_attempt smallint)
returns boolean language sql stable security definer set search_path = '' as $$
  select exists (
    select from public.notification_deliveries n
    join public.deadlines d on d.user_id = n.user_id and d.external_id = n.external_id and d.due_at = n.due_at
    join public.sync_state s on s.user_id = d.user_id and s.status = 'connected'
    join public.user_settings u on u.user_id = n.user_id and u.reminders_enabled
    where n.id = p_id and n.attempts = p_attempt and n.status = 'sending'
      and n.next_attempt_at > now() and n.due_at > now()
      and n.hours_before = any(u.reminder_hours) and d.completion_state <> 'unknown'
      and least(d.last_synced_at, s.last_success_at) >= now() - make_interval(mins => u.sync_interval * 2 + 5)
  );
$$;

create function public.finish_reminder(p_id uuid, p_attempt smallint, p_outcome text)
returns void language plpgsql security definer set search_path = '' as $$
begin
  if p_outcome = 'invalid' then
    delete from public.push_subscriptions p using public.notification_deliveries n
      where n.id = p_id and n.attempts = p_attempt and n.status = 'sending' and p.id = n.subscription_id;
  elsif p_outcome in ('sent', 'failed', 'retry') then
    update public.notification_deliveries set status = case
      when p_outcome = 'retry' and attempts < 3 then 'pending'
      when p_outcome = 'sent' then 'sent'
      else 'failed' end,
      next_attempt_at = now() + make_interval(mins => attempts * 2)
      where id = p_id and attempts = p_attempt and status = 'sending';
  end if;
end;
$$;

revoke all on function public.claim_reminders() from public, anon, authenticated;
revoke all on function public.can_send_reminder(uuid, smallint) from public, anon, authenticated;
revoke all on function public.finish_reminder(uuid, smallint, text) from public, anon, authenticated;
grant execute on function public.claim_reminders() to service_role;
grant execute on function public.can_send_reminder(uuid, smallint) to service_role;
grant execute on function public.finish_reminder(uuid, smallint, text) to service_role;

commit;
