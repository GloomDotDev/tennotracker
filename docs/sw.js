// Offline use. postbuild.py fills in the files to keep and a fingerprint of them, so
// every release gets its own cache and the one before it is thrown away.
const CACHE = "tennotracker-" + "716b9d5d85137cf1";
const FILES = ["./", "favicon.svg", "fonts/LICENSE-fontsource-inter.txt", "fonts/inter-latin-400-normal.woff2", "fonts/inter-latin-500-normal.woff2", "fonts/inter-latin-600-normal.woff2", "fonts/inter-latin-700-normal.woff2", "fonts/inter-latin-ext-400-normal.woff2", "fonts/inter-latin-ext-500-normal.woff2", "fonts/inter-latin-ext-600-normal.woff2", "fonts/inter-latin-ext-700-normal.woff2", "icons/apple-touch-icon.png", "icons/icon-192.png", "icons/icon-512.png", "icons/icon-maskable-512.png", "manifest.webmanifest", "style-5a45d831476c0aea.css", "tennotracker-521e4338a97cd065.js", "tennotracker-62e6e987ad228d3e_bg.wasm"];

self.addEventListener("install", (e) => {
  e.waitUntil((async () => {
    const cache = await caches.open(CACHE);
    // Past the browser's own cache, so that a new release is not filled with old copies.
    await cache.addAll(FILES.map((file) => new Request(file, { cache: "reload" })));
    await self.skipWaiting();
  })());
});

self.addEventListener("activate", (e) => {
  e.waitUntil((async () => {
    // Only this site's caches: the owner's other github.io pages share the storage.
    const old = (await caches.keys()).filter((name) => name.startsWith("tennotracker-") && name !== CACHE);
    await Promise.all(old.map((name) => caches.delete(name)));
    // Left by notifications, which have been taken out.
    await caches.delete("tt-told");
    await self.clients.claim();
  })());
});

self.addEventListener("fetch", (e) => {
  // Live data comes from other sites. It is left to the page, which copes without it.
  if (e.request.method !== "GET" || !e.request.url.startsWith(self.registration.scope)) return;
  if (e.request.mode === "navigate") e.respondWith(page(e.request));
  else e.respondWith(caches.match(e.request, { cacheName: CACHE }).then((kept) => kept ?? fetch(e.request)));
});

// The newest page when the network answers in good time, otherwise the kept one.
async function page(request) {
  const giveUp = new AbortController();
  const timer = setTimeout(() => giveUp.abort(), 4000);
  try {
    const answer = await fetch(request, { signal: giveUp.signal });
    // A server in trouble is no better than none. Anything else, a redirect or a missing page included, stands.
    if (answer.status < 500) return answer;
  } catch {
    // Offline, or too slow to wait for.
  } finally {
    clearTimeout(timer);
  }
  return (await caches.match("./", { cacheName: CACHE })) ?? fetch(request);
}
