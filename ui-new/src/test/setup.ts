import { afterAll, afterEach, beforeAll } from "vitest";
import { queryClient } from "@/app/queryClient";
import { clearToasts } from "@/lib/useToast";
import { worker } from "@/test/msw/browser";

beforeAll(async () => {
  await worker.start({
    onUnhandledFrame: "error",
    serviceWorker: {
      url: "/mockServiceWorker.js"
    }
  });
});

afterEach(() => {
  worker.resetHandlers();
  queryClient.clear();
  clearToasts();
  document.body.innerHTML = "";
});

afterAll(async () => {
  await worker.stop();
});

