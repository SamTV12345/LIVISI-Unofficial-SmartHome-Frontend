import { afterAll, afterEach, beforeAll } from "vitest";
import { queryClient } from "@/app/queryClient";
import { worker } from "@/test/msw/browser";

beforeAll(async () => {
  await worker.start({
    onUnhandledRequest: "error",
    serviceWorker: {
      url: "/mockServiceWorker.js"
    }
  });
});

afterEach(() => {
  worker.resetHandlers();
  queryClient.clear();
  document.body.innerHTML = "";
});

afterAll(async () => {
  await worker.stop();
});

