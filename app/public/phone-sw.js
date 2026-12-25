// Keeps the page itself on the phone, so Yeacrew opens and can say "computer not reachable" when it is asleep.
// Only Yeacrew's own files are kept, never chats, files or anything you typed.
const CACHE = 'yeacrew-shell';
self.addEventListener('install', () => self.skipWaiting());
self.addEventListener('activate', (e) => e.waitUntil(self.clients.claim()));
self.addEventListener('fetch', (e) => {
  const u = new URL(e.request.url);
  if (e.request.method !== 'GET' || u.origin !== location.origin || u.pathname.startsWith('/api') || u.pathname === '/ws') return;
  const key = u.pathname;
  e.respondWith(
    (async () => {
      const cache = await caches.open(CACHE);
      const stop = new AbortController();
      const t = setTimeout(() => stop.abort(), 5000);
      try {
        const r = await fetch(e.request, { signal: stop.signal });
        if (r.ok) cache.put(key, r.clone());
        return r;
      } catch (x) {
        const kept = await cache.match(key);
        if (kept) return kept;
        throw x;
      } finally {
        clearTimeout(t);
      }
    })(),
  );
});
