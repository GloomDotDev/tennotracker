// Offline use and notifications. postbuild.py fills in the files to keep and a fingerprint of them, so
// every release gets its own cache and the one before it is thrown away.
const CACHE = "tennotracker-" + "196216a93a0848da";
const FILES = ["./", "favicon.svg", "fonts/LICENSE-fontsource-inter.txt", "fonts/inter-latin-400-normal.woff2", "fonts/inter-latin-500-normal.woff2", "fonts/inter-latin-600-normal.woff2", "fonts/inter-latin-700-normal.woff2", "fonts/inter-latin-ext-400-normal.woff2", "fonts/inter-latin-ext-500-normal.woff2", "fonts/inter-latin-ext-600-normal.woff2", "fonts/inter-latin-ext-700-normal.woff2", "icons/apple-touch-icon.png", "icons/badge-96.png", "icons/icon-192.png", "icons/icon-512.png", "icons/icon-maskable-512.png", "manifest.webmanifest", "style-1dbd4ac39e958f6d.css", "tennotracker-2de491d3d05fed53.js", "tennotracker-7fbb1128019b8d00_bg.wasm"];
// What has been announced, so that an open page and a push do not both ring. Kept from release to release.
const TOLD = "tt-told";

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

// Notices from an open page, and pushed ones from the GitHub job (push/send.py).
self.addEventListener("message", (e) => {
  if (e.data?.notice) e.waitUntil(announce(e.data.notice, false));
});
self.addEventListener("push", (e) => {
  let notice = {};
  try { notice = e.data.json(); } catch {}
  e.waitUntil(announce(notice, true));
});

async function announce({ title, body, tag }, pushed) {
  const told = await caches.open(TOLD);
  const mark = tag && new Request("told/" + encodeURIComponent(tag));
  const again = Boolean(mark && (await told.match(mark)));
  // A push has to show something, so a repeat from there is shown without a sound.
  if (again && !pushed) return;
  if (mark) await told.put(mark, new Response(""));
  await Promise.all((await told.keys()).slice(0, -100).map((old) => told.delete(old)));
  await self.registration.showNotification(String(title || "Tenno Tracker"), {
    body: String(body || ""), tag: tag || undefined, silent: again, icon: "icons/icon-192.png", badge: "icons/badge-96.png",
  });
}

self.addEventListener("notificationclick", (e) => {
  e.notification.close();
  e.waitUntil((async () => {
    const open = await self.clients.matchAll({ type: "window", includeUncontrolled: true });
    const here = open.find((client) => client.url.startsWith(self.registration.scope));
    return here ? here.focus() : self.clients.openWindow("./");
  })());
});
