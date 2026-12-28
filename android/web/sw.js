// Menyimpan seluruh aplikasi di perangkat, jadi bisa dibuka tanpa internet dan semua berkasnya
// selalu dari versi yang sama. Baris di bawah diisi oleh tools/build_web.sh setiap kali disusun.
const VERSION = 'dev', FILES = [];
const NAME = 'utakaze-' + VERSION;

self.addEventListener('install', event => event.waitUntil(caches.open(NAME).then(cache => cache.addAll(FILES.map(file => new Request(file, { cache: 'reload' }))))));
self.addEventListener('activate', event => event.waitUntil((async () => {
  for (const name of await caches.keys()) if (name.startsWith('utakaze-') && name !== NAME) await caches.delete(name);
  await self.clients.claim();
})()));
self.addEventListener('message', event => { if (event.data === 'pakai') self.skipWaiting(); });
self.addEventListener('fetch', event => {
  const { request } = event;
  if (request.method !== 'GET' || !request.url.startsWith(self.registration.scope)) return;
  event.respondWith((async () => {
    const cache = await caches.open(NAME);
    const saved = await cache.match(request.mode === 'navigate' ? './' : request, { ignoreSearch: true });
    if (saved) return saved;
    // Font untuk huruf Jepang, Korea, dan Mandarin disimpan saat pertama kali dipakai
    const reply = await fetch(request);
    if (reply.ok && request.url.includes('/font/')) cache.put(request, reply.clone());
    return reply;
  })());
});
