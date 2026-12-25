import { http, HttpResponse } from "msw";

export const handlers = [
  http.get("/notifications", () => HttpResponse.json({
    messages: [], push: { public_key: "", devices: [] }, sms: { has_api_key: false, sender: "", recipients: [] }
  })),
  // Default mock keeps Settings page deterministic in tests.
  http.get("/usb_storage", () => HttpResponse.json({ external_storage: false })),
  http.get("/unmount", () => HttpResponse.json({ ok: true }))
];

