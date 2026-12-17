// Service worker of the HexaBit web version: keeps all files for offline use.
//
// BUILD is replaced when building (web/stamp-sw.sh, web/stamp-sw.ps1) with
// the version from Cargo.toml plus a hash of the built files. Every new build
// therefore changes this file, which makes the browser install the new
// version in the background. It then waits until the user taps "update" in
// the app (message "skipWaiting", see index.html).

const BUILD = "__HEXABIT_BUILD__";
const CACHE = `hexabit-${BUILD}`;

// Relative paths: the app runs under a sub path (GitHub Pages: /HexaBit/).
const FILES = [
    "./",
    "./index.html",
    "./hexabit.js",
    "./hexabit_bg.wasm",
    "./manifest.json",
    "./icons/icon-192.png",
    "./icons/icon-512.png",
    "./icons/icon-maskable-512.png",
    "./icons/apple-touch-icon.png",
];

self.addEventListener("install", (event) => {
    // "reload": bypass the HTTP cache, so the cache really gets the new files.
    event.waitUntil(
        caches.open(CACHE).then((cache) =>
            cache.addAll(FILES.map((url) => new Request(url, { cache: "reload" })))
        )
    );
});

self.addEventListener("activate", (event) => {
    // Remove the files of older versions.
    event.waitUntil(
        caches.keys().then((keys) =>
            Promise.all(
                keys
                    .filter((key) => key.startsWith("hexabit-") && key !== CACHE)
                    .map((key) => caches.delete(key))
            )
        )
    );
});

self.addEventListener("message", (event) => {
    if (event.data === "skipWaiting") {
        self.skipWaiting();
    }
});

// Cache first: the app works the same online and offline. Updates come
// through a new service worker, not through the network on every start.
self.addEventListener("fetch", (event) => {
    const request = event.request;
    if (request.method !== "GET" || new URL(request.url).origin !== self.location.origin) {
        return;
    }
    event.respondWith(
        caches.open(CACHE).then(async (cache) => {
            const key = request.mode === "navigate" ? "./index.html" : request;
            const cached = await cache.match(key, { ignoreSearch: true });
            return cached || fetch(request);
        })
    );
});
