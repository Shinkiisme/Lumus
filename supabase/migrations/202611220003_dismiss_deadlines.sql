begin;

create table public.dismissed_deadlines (
  user_id uuid not null references public.sync_state (user_id) on delete cascade,
  external_id text not null check (external_id ~ '^assign:[1-9][0-9]{0,14}$'),
  primary key (user_id, external_id)
);

alter table public.dismissed_deadlines enable row level security;
revoke all on public.dismissed_deadlines from public, anon, authenticated;

create function public.skip_dismissed_deadline() returns trigger
language plpgsql set search_path = '' as $$
begin
  if exists (
    select from public.dismissed_deadlines
    where user_id = new.user_id and external_id = new.external_id
  ) then
    return null;
  end if;
  return new;
end;
$$;

create trigger skip_dismissed_deadline
  before insert on public.deadlines for each row
  execute function public.skip_dismissed_deadline();

create function public.dismiss_deadlines(p_ids text[]) returns integer
language plpgsql security definer set search_path = '' as $$
declare
  owner_id uuid := auth.uid();
  removed integer;
begin
  if owner_id is null then
    raise exception 'Sign in to remove deadlines' using errcode = '42501';
  end if;
  if p_ids is null or cardinality(p_ids) not between 1 and 1000 or exists (
    select from unnest(p_ids) as ids(id) where id is null or id !~ '^assign:[1-9][0-9]{0,14}$'
  ) then
    raise exception 'Invalid deadline IDs' using errcode = '22023';
  end if;

  -- The collector also locks this row before upserting deadlines.
  perform 1 from public.sync_state where user_id = owner_id for update;
  if not found then return 0; end if;

  with removed_rows as (
    delete from public.deadlines
    where user_id = owner_id and external_id = any(p_ids)
    returning external_id
  )
  insert into public.dismissed_deadlines (user_id, external_id)
    select owner_id, external_id from removed_rows
    on conflict do nothing;
  get diagnostics removed = row_count;
  return removed;
end;
$$;

revoke all on function public.skip_dismissed_deadline() from public, anon, authenticated;
revoke all on function public.dismiss_deadlines(text[]) from public, anon, authenticated;
grant execute on function public.dismiss_deadlines(text[]) to authenticated;

commit;
