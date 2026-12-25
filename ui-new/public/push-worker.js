// Shows the messages that the gateway sends. It keeps nothing and does not touch the pages.
self.addEventListener("install", () => self.skipWaiting());
self.addEventListener("activate", (event) => event.waitUntil(self.clients.claim()));

self.addEventListener("push", (event) => {
    let message = {};
    try {
        message = event.data.json();
    } catch {
        // A browser takes the permission away from whoever gets a push and shows nothing.
    }
    event.waitUntil(self.registration.showNotification(message.title || "LIVISI", {
        body: message.text || "",
        icon: "/ui/icons/icon-192.png"
    }));
});

self.addEventListener("notificationclick", (event) => {
    event.notification.close();
    event.waitUntil(self.clients.matchAll({type: "window", includeUncontrolled: true})
        .then(([open]) => open ? open.focus() : self.clients.openWindow("/ui/")));
});
