// Menyimpan seluruh aplikasi di perangkat, jadi bisa dibuka tanpa internet dan semua berkasnya
// selalu dari versi yang sama. Baris di bawah diisi oleh tools/build_web.sh setiap kali disusun.
const VERSION = '0.24.0-8f30ff205f', FILES = ['./','version.txt','app.js','core.js','draw.js','edit.js','fonts/anton-400.ttf','fonts/bangers-400.ttf','fonts/caveat-700.ttf','fonts/pacifico-400.ttf','fonts/permanent-marker-400.ttf','fonts/press-start-2p-400.ttf','fonts/shippori-mincho-600.ttf','fonts/zen-kaku-gothic-new-400.ttf','fonts/zen-kaku-gothic-new-700.ttf','home.js','icon-180.png','icon-512.png','index.html','layer.js','library.js','manifest.webmanifest','panel.js','reading.bin','songs.js','style.css','touch.js','update.js','utakaze.wasm','worker.js'];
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
