// Service Worker mínimo para habilitar instalabilidad PWA bajo HTTPS sin cachear /api/*.
self.addEventListener('install', () => {
  self.skipWaiting();
});

self.addEventListener('activate', (event) => {
  event.waitUntil(self.clients.claim());
});

self.addEventListener('fetch', () => {
  // Pass-through: nunca intercepta ni sirve estado obsoleto de /api/*.
});
