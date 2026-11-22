import { defineConfig } from '@playwright/test';

export default defineConfig({
  testDir: './tests',
  use: {
    baseURL: 'http://127.0.0.1:3200',
    ...(process.env.COURSEFLOW_TEST_CHROME ? { channel: 'chrome' } : {}),
  },
  webServer: [{
    command: 'node tests/fixtures/workspace.mjs',
    port: 3211,
  }, {
    command: 'pnpm --filter @courseflow/web dev --port 3200 --hostname 127.0.0.1',
    url: 'http://127.0.0.1:3200/',
    env: {
      NEXT_PUBLIC_SITE_URL: 'http://127.0.0.1:3200',
      NEXT_PUBLIC_SUPABASE_URL: 'http://127.0.0.1:3211',
      NEXT_PUBLIC_SUPABASE_PUBLISHABLE_KEY: 'sb_publishable_fixture_only',
      NEXT_PUBLIC_VAPID_PUBLIC_KEY: '',
    },
    timeout: 30_000,
  }],
});
