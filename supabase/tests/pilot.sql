-- Run in a disposable database with the CourseFlow migrations installed.
\set ON_ERROR_STOP on
begin;
create function pg_temp.expect(result boolean, description text) returns void language plpgsql as $$
begin
  if result is not true then raise exception '%', description; end if;
end;
$$;

insert into auth.users (id) values
  ('234c27a3-fdab-4015-99d2-6c239d96def1'),
  ('234c27a3-fdab-4015-99d2-6c239d96def2');
\set first_user '234c27a3-fdab-4015-99d2-6c239d96def1'
\set second_user '234c27a3-fdab-4015-99d2-6c239d96def2'
\set account_hash 'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa'

set local role authenticated;
select set_config('request.jwt.claim.sub', :'first_user', true) as configured \gset
select public.create_extension_pairing() as code \gset
reset role;

set local role anon;
select public.redeem_extension_pairing(:'code', 'Test browser') as device \gset
select (:'device'::jsonb->>'token') as token, (:'device'::jsonb->>'device_id') as device_id \gset
select pg_temp.expect(not has_function_privilege('anon', 'public.create_extension_pairing()', 'EXECUTE'), 'Anonymous users cannot mint codes');
select pg_temp.expect(not has_table_privilege('anon', 'public.deadlines', 'SELECT'), 'Anonymous users cannot read deadlines');
select public.begin_assignment_sync(:'token')->>'run_id' as run \gset
select pg_temp.expect(public.begin_assignment_sync(:'token')->>'status' = 'busy', 'Concurrent begin returns busy');
select pg_temp.expect(public.finish_assignment_sync(
  :'token', 'aaaaaaaa-aaaa-4aaa-aaaa-aaaaaaaaaaaa', 'connected', :'account_hash', '[]', '{}'
)->>'status' = 'obsolete', 'A different run cannot overwrite the current run');
select public.finish_assignment_sync(
  :'token', :'run', 'connected', :'account_hash',
  '[{"external_id":"assign:42","course_id":9,"course_name":"Database","title":"Lab","due_at":"2026-11-22T16:00:00.000Z","completion_state":"draft"}]', '{}'
) as outcome \gset
select pg_temp.expect(:'outcome'::jsonb->>'status' = 'connected', 'First collection succeeds');
select pg_temp.expect(public.finish_assignment_sync(
  :'token', :'run', 'connected', :'account_hash', '[]', '{assign:42}'
)->>'repeated' = 'true', 'Repeated finalize is idempotent');
reset role;
select pg_temp.expect((select count(*) from public.extension_pairings) = 0, 'Code is consumed');

set local role authenticated;
select set_config('request.jwt.claim.sub', :'second_user', true) as configured \gset
select pg_temp.expect(not exists (select from public.deadlines), 'Other user cannot read deadlines');
select pg_temp.expect(not exists (select id from public.extension_devices), 'Other user cannot list devices');
with deleted as (
  delete from public.extension_devices where id = :'device_id' returning id
)
select pg_temp.expect(not exists (select from deleted), 'Other user cannot revoke the device');
select set_config('request.jwt.claim.sub', :'first_user', true) as configured \gset
select pg_temp.expect((select count(*) from public.deadlines) = 1, 'Owner sees one deadline');
select pg_temp.expect(not has_column_privilege('authenticated','public.extension_devices','token_hash','SELECT'), 'Browser cannot read token hashes');
reset role;

update public.sync_state set last_attempt_at = now() - interval '5 minutes';
set local role anon;
select public.begin_assignment_sync(:'token')->>'run_id' as run \gset
select public.finish_assignment_sync(:'token', :'run', 'partial', :'account_hash', '[]', '{assign:42}') as outcome \gset
reset role;
select pg_temp.expect((select count(*) from public.deadlines) = 1, 'Partial synchronization retains previously stored records');

update public.sync_state set last_attempt_at = now() - interval '5 minutes';
set local role anon;
select public.begin_assignment_sync(:'token')->>'run_id' as run \gset
select public.finish_assignment_sync(:'token', :'run', 'login_required', null, '[]', '{assign:42}') as outcome \gset
reset role;
select pg_temp.expect((select count(*) from public.deadlines) = 1, 'The login-required path preserves records');

update public.sync_state set last_attempt_at = now() - interval '5 minutes';
set local role anon;
select public.begin_assignment_sync(:'token')->>'run_id' as run \gset
select public.finish_assignment_sync(:'token', :'run', 'connected',
  repeat('b', 64), '[]', '{assign:42}') as outcome \gset
reset role;
select pg_temp.expect(:'outcome'::jsonb->>'status' = 'account_mismatch', 'Moodle account changes cannot upload changes');
select pg_temp.expect((select count(*) from public.deadlines) = 1, 'Mismatched account preserves records');

update public.sync_state set last_attempt_at = now() - interval '5 minutes';
set local role anon;
select public.begin_assignment_sync(:'token')->>'run_id' as run \gset
select public.finish_assignment_sync(:'token', :'run', 'connected', :'account_hash', '[]', '{}') as outcome \gset
reset role;
select pg_temp.expect((select count(*) from public.deadlines) = 1, 'Absence in the next response does not delete a deadline');

insert into public.user_settings (user_id, reminders_enabled) values (:'first_user', true);
update public.deadlines set due_at = now() + interval '23 hours 59 minutes';
insert into public.push_subscriptions (user_id, endpoint, p256dh, auth_key)
values (:'first_user', 'https://fcm.googleapis.com/fixture', repeat('a', 87), repeat('b', 22));
set local role service_role;
select id as claimed, attempt as attempt from public.claim_reminders() \gset
select pg_temp.expect(public.can_send_reminder(:'claimed', :attempt::smallint), 'Recent actionable deadlines can trigger a reminder');
select pg_temp.expect((select count(*) from public.claim_reminders()) = 0, 'A second job cannot claim the same delivery');
reset role;
update public.notification_deliveries set next_attempt_at = now() - interval '1 minute' where id = :'claimed';
set local role service_role;
select id as reclaimed, attempt as new_attempt from public.claim_reminders() \gset
select pg_temp.expect(:'reclaimed' = :'claimed' and :new_attempt = :attempt + 1, 'Expired claim can be retried');
select pg_temp.expect(not public.can_send_reminder(:'claimed', :attempt::smallint), 'Expired attempt cannot send');
select public.finish_reminder(:'claimed', :attempt::smallint, 'sent');
select pg_temp.expect(public.can_send_reminder(:'claimed', :new_attempt::smallint), 'Expired attempt cannot finish the new attempt');
select public.finish_reminder(:'claimed', :new_attempt::smallint, 'sent');
reset role;

update public.sync_state set last_attempt_at = now() - interval '5 minutes';
set local role anon;
select public.begin_assignment_sync(:'token')->>'run_id' as run \gset
select public.finish_assignment_sync(:'token', :'run', 'connected', :'account_hash', '[]', '{assign:42}') as outcome \gset
reset role;
select pg_temp.expect(not exists (select from public.deadlines), 'Explicit completion removes the deadline');
select pg_temp.expect(not exists (select from public.notification_deliveries), 'Completion removes related reminder metadata');

insert into public.sync_state (user_id) values (:'second_user');
insert into public.deadlines (user_id, external_id, course_id, course_name, title, due_at, completion_state, last_synced_at)
values
  (:'first_user', 'assign:50', 9, 'Database', 'Remove this', now() + interval '6 hours', 'draft', now()),
  (:'first_user', 'assign:51', 9, 'Database', 'Remove as well', now() + interval '6 hours', 'not_submitted', now()),
  (:'first_user', 'assign:52', 9, 'Database', 'Keep this', now() + interval '6 hours', 'not_submitted', now()),
  (:'second_user', 'assign:50', 9, 'Database', 'Another user’s copy', now() + interval '6 hours', 'draft', now());
insert into public.notification_deliveries (user_id, external_id, subscription_id, due_at, hours_before)
select d.user_id, d.external_id, s.id, d.due_at, 6
from public.deadlines d join public.push_subscriptions s using (user_id) where d.external_id = 'assign:50';

set local role authenticated;
select set_config('request.jwt.claim.sub', :'second_user', true) as configured \gset
select pg_temp.expect(public.dismiss_deadlines(array['assign:51']) = 0, 'A user cannot dismiss another user’s deadline');
select set_config('request.jwt.claim.sub', :'first_user', true) as configured \gset
select pg_temp.expect(public.dismiss_deadlines(array['assign:50','assign:51','assign:50']) = 2, 'The owner can dismiss selected deadlines together');
select pg_temp.expect(public.dismiss_deadlines(array['assign:50','assign:51']) = 0, 'Repeated dismissal is safe');
select pg_temp.expect(not has_table_privilege('authenticated', 'public.dismissed_deadlines', 'SELECT'), 'Dismissal IDs are not exposed to clients');
select pg_temp.expect(not has_function_privilege('anon', 'public.dismiss_deadlines(text[])', 'EXECUTE'), 'Unauthenticated dismissal is not allowed');
reset role;
select pg_temp.expect(exists (select from public.deadlines where user_id = :'second_user' and external_id = 'assign:50'), 'The same assignment remains visible to the other user');
select pg_temp.expect(not exists (select from public.notification_deliveries), 'Dismissing a deadline cancels related reminders');

update public.sync_state set last_attempt_at = now() - interval '5 minutes' where user_id = :'first_user';
set local role anon;
select public.begin_assignment_sync(:'token')->>'run_id' as run \gset
select public.finish_assignment_sync(
  :'token', :'run', 'connected', :'account_hash',
  '[{"external_id":"assign:50","course_id":9,"course_name":"Database","title":"Old sync payload","due_at":"2026-11-22T16:00:00.000Z","completion_state":"draft"},
    {"external_id":"assign:53","course_id":9,"course_name":"Database","title":"New deadline","due_at":"2026-11-22T17:00:00.000Z","completion_state":"not_submitted"}]', '{}'
) as outcome \gset
reset role;
select pg_temp.expect(:'outcome'::jsonb->>'status' = 'connected', 'Sync still succeeds with dismissed items in its payload');
select pg_temp.expect((select array_agg(external_id order by external_id) from public.deadlines where user_id = :'first_user') = array['assign:52','assign:53'], 'Sync skips dismissed work and preserves other deadlines');

set local role authenticated;
select set_config('request.jwt.claim.sub', :'first_user', true) as configured \gset
delete from public.extension_devices where id = :'device_id';
reset role;
set local role anon;
select pg_temp.expect(public.begin_assignment_sync(:'token')->>'status' = 'revoked', 'Revocation invalidates the token');
reset role;

set local role authenticated;
select set_config('request.jwt.claim.sub', :'first_user', true) as configured \gset
select pg_temp.expect(public.reset_courses_binding(), 'An owner without paired devices can reset the Moodle binding');
reset role;
select pg_temp.expect(not exists (select from public.sync_state where user_id = :'first_user'), 'Reset removed the account binding');
select pg_temp.expect(not exists (select from public.dismissed_deadlines where user_id = :'first_user'), 'Reset clears the dismissed IDs for that Courses account');

rollback;
