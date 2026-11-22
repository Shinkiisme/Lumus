-- Run after creating Vault secrets courseflow_project_url and courseflow_cron_key.
select cron.schedule(
  'courseflow-deadline-reminders',
  '*/5 * * * *',
  $job$
  select net.http_post(
    url := (select decrypted_secret from vault.decrypted_secrets where name = 'courseflow_project_url')
      || '/functions/v1/send-reminders',
    headers := jsonb_build_object(
      'content-type', 'application/json',
      'x-courseflow-job-key', (select decrypted_secret from vault.decrypted_secrets where name = 'courseflow_cron_key')
    ),
    body := '{}'::jsonb,
    timeout_milliseconds := 65000
  );
  $job$
);
