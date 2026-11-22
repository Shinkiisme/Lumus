import { expect, test } from '@playwright/test';

test('landing keeps help in separate views and gates the workspace', async ({ page }) => {
  await page.goto('/');
  await expect(page.getByRole('heading', { level: 1 })).toContainText('hạn nộp Courses');
  await page.getByRole('link', { name: 'Câu hỏi' }).click();
  await page.getByText('Đồng bộ có cần giữ tab Courses mở không?').click();
  await expect(page.getByText(/Brave có thể đồng bộ nền/)).toBeVisible();
  await page.getByRole('link', { name: 'Mở ứng dụng' }).click();
  await expect(page.getByRole('button', { name: 'Bắt đầu với Google' })).toBeVisible();
});

test('public pages fit a short phone with help expanded', async ({ page }) => {
  await page.setViewportSize({ width: 320, height: 568 });
  for (const path of ['/', '/?info=setup', '/?info=faq', '/privacy', '/privacy?section=devices', '/privacy?section=english']) {
    await page.goto(path);
    await expect(page.getByRole('heading', { level: 1 })).toBeVisible();
    if (path.endsWith('faq')) await page.getByText('Đồng bộ có cần giữ tab Courses mở không?').click();
    const dimensions = await page.evaluate(() => [document.documentElement.scrollWidth, document.documentElement.scrollHeight]);
    expect(dimensions, path).toEqual([320, 568]);
  }
});

test('landing and PWA assets work on a narrow viewport', async ({ page, request }) => {
  await page.setViewportSize({ width: 375, height: 812 });
  await page.goto('/');
  await expect(page.getByRole('heading', { level: 1 })).toBeVisible();
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(375);
  const manifest = await request.get('/manifest.webmanifest');
  expect(manifest.ok()).toBe(true);
  expect(await manifest.json()).toMatchObject({ start_url: '/dashboard', display: 'standalone' });
  expect((await request.get('/icons/192')).headers()['content-type']).toBe('image/png');
  expect((await request.get('/sw.js')).ok()).toBe(true);
});
