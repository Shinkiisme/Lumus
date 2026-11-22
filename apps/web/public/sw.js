const activeTags = new Set();
const cachePrefix = 'courseflow-reminders-';

async function showOnce(data) {
  if (activeTags.has(data.tag)) return;
  activeTags.add(data.tag);
  try {
    const day = Math.floor(Date.now() / 86_400_000);
    const bucket = cachePrefix + day;
    const marker = new URL('/.well-known/courseflow-reminder/' + data.tag, self.location.origin);
    try {
      const cache = await caches.open(bucket);
      const yesterday = await caches.match(marker, { cacheName: cachePrefix + (day - 1) });
      if (yesterday || await cache.match(marker)) return;
      await cache.put(marker, new Response('seen'));
      const oldBuckets = (await caches.keys()).filter((key) =>
        key.startsWith(cachePrefix) && Number(key.slice(cachePrefix.length)) < day - 1);
      await Promise.all(oldBuckets.map((key) => caches.delete(key)));
    } catch {
      // The notification tag also replaces any currently visible copy.
    }
    await self.registration.showNotification(data.title, {
      body: data.body, tag: data.tag, icon: '/icons/192', data: { assignment: data.assignment },
    });
  } finally {
    activeTags.delete(data.tag);
  }
}

self.addEventListener('push', (event) => {
  let data;
  try { data = event.data?.json(); } catch { return; }
  if (!data || typeof data.title !== 'string' || typeof data.body !== 'string' ||
      !/^[0-9a-f-]{36}$/.test(data.tag) || !/^assign:[1-9][0-9]{0,14}$/.test(data.assignment)) return;
  event.waitUntil(showOnce(data));
});

self.addEventListener('notificationclick', (event) => {
  event.notification.close();
  const assignment = event.notification.data?.assignment;
  if (!/^assign:[1-9][0-9]{0,14}$/.test(assignment)) return;
  const url = new URL('/dashboard', self.location.origin);
  url.searchParams.set('assignment', assignment);
  event.waitUntil(self.clients.openWindow(url.href));
});
