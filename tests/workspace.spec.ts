import { expect, test, type Page } from '@playwright/test';

const fixture = 'http://127.0.0.1:3211';

test.beforeEach(async ({ context, request }) => {
  const value = await (await request.get(fixture + '/fixture/session')).json();
  await context.addCookies([{ name: 'sb-127-auth-token', value, url: 'http://127.0.0.1:3200', httpOnly: true }]);
});

async function expectViewToFit(page: Page) {
  await expect.poll(() => page.evaluate(() => {
    const root = document.documentElement;
    const itemsFit = [...document.querySelectorAll('.viewport-items')].every((container) => {
      const last = container.querySelector('li:last-child, a:last-child, .empty');
      return !last || last.getBoundingClientRect().bottom <= container.getBoundingClientRect().bottom + 1;
    });
    return root.scrollHeight <= innerHeight && root.scrollWidth <= innerWidth && itemsFit;
  })).toBe(true);
}

test('selects deadlines across pages and stays removed after refresh', async ({ page, request }) => {
  await page.setViewportSize({ width: 320, height: 568 });
  await page.goto('/dashboard');
  await expect(page.getByRole('heading', { name: 'Hạn nộp' })).toBeVisible();
  await expectViewToFit(page);
  await page.getByRole('button', { name: 'Chọn', exact: true }).click();
  await page.getByRole('checkbox', { name: /Chọn Bài nộp số 1 có/ }).check();
  await page.getByRole('button', { name: 'Trang sau' }).click();
  const nextSelected = page.getByRole('checkbox').first();
  await expect(nextSelected).toBeVisible();
  const secondLabel = (await nextSelected.getAttribute('aria-label'))!;
  const id = secondLabel.split(' ').at(-1)!;
  await nextSelected.check();
  await expectViewToFit(page);
  const remove = page.getByRole('button', { name: 'Xóa hạn nộp đã chọn' });
  page.once('dialog', (dialog) => dialog.dismiss());
  await remove.click();
  expect(await (await request.get(fixture + '/fixture/removed')).json()).toEqual([]);
  page.once('dialog', (dialog) => dialog.accept());
  await remove.click();
  await expect(page.getByRole('status')).toContainText('Đã xóa 2 hạn nộp');
  expect(await (await request.get(fixture + '/fixture/removed')).json()).toEqual(['assign:1', 'assign:' + id]);
  await page.reload();
  await expect(page.getByText('34 hạn nộp', { exact: true })).toBeVisible();
  await expect(page.getByText(/Bài nộp số 1 có tiêu đề/)).toHaveCount(0);
});

test('calendar and every settings section fit a short phone and desktop', async ({ page }) => {
  for (const viewport of [{ width: 320, height: 568 }, { width: 390, height: 844 }, { width: 1440, height: 900 }]) {
    await page.setViewportSize(viewport);
    await page.goto('/dashboard?view=calendar');
    await expect(page.getByRole('heading', { name: 'Lịch', exact: true })).toBeVisible();
    await expectViewToFit(page);
    await page.getByLabel('Chế độ lịch').selectOption('week');
    await expect(page.locator('.day-cell')).toHaveCount(7);
    await expectViewToFit(page);
    await page.goto('/dashboard?view=settings');
    await expect(page.getByRole('heading', { name: 'Hiển thị và đồng bộ' })).toBeVisible();
    await expectViewToFit(page);
    for (const name of ['Nhắc hạn', 'Extension', 'Tài khoản']) {
      await page.getByRole('button', { name, exact: true }).click();
      await expectViewToFit(page);
    }
  }
});

test('saving reminders preserves display settings', async ({ page, request }) => {
  await page.goto('/dashboard?view=settings');
  await page.getByRole('button', { name: 'Nhắc hạn' }).click();
  await page.getByLabel('Bật thông báo deadline').check();
  await page.getByRole('button', { name: 'Lưu thiết lập' }).click();
  await expect(page.getByRole('status')).toContainText('Đã lưu thiết lập');
  expect(await (await request.get(fixture + '/fixture/settings')).json()).toMatchObject({
    theme: 'light', language: 'vi', timezone: 'Asia/Ho_Chi_Minh', sync_interval: 15, reminders_enabled: true,
  });
});

test('switching tabs stays in the browser and keeps back navigation', async ({ page }) => {
  await page.goto('/dashboard');
  await expect(page.getByRole('heading', { name: 'Hạn nộp' })).toBeVisible();
  const requests: string[] = [];
  page.on('request', (request) => { if (request.url().includes('127.0.0.1:3200')) requests.push(request.url()); });
  const nav = page.getByRole('navigation', { name: 'Điều hướng' });
  await nav.getByRole('link', { name: 'Lịch' }).click();
  await expect(page.getByRole('heading', { name: 'Lịch', exact: true })).toBeVisible();
  await expect(page).toHaveURL(/view=calendar$/);
  await nav.getByRole('link', { name: 'Cài đặt' }).click();
  await expect(page.getByRole('heading', { name: 'Hiển thị và đồng bộ' })).toBeVisible();
  await page.goBack();
  await expect(page.getByRole('heading', { name: 'Lịch', exact: true })).toBeVisible();
  await nav.getByRole('link', { name: 'Hạn nộp' }).click();
  await expect(page.getByRole('button', { name: 'Chọn', exact: true })).toBeVisible();
  expect(requests.filter((url) => url.includes('/dashboard'))).toEqual([]);
});
