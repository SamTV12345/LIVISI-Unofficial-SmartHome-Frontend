import {expect, test} from "@playwright/test";
import {mock} from "./mock";

const PLUG = "3ab75667305a4db88fa62c3944fda20a";

test("the watchdog shows what does not work, and keeps what it shall watch", async ({page, request}) => {
    const api = mock(request);
    await page.goto("/ui/settings/watchdog");
    await expect(page.getByText("Everything is fine.")).toBeVisible();

    await api.fail("GET", "/device/states", 200, [{id: PLUG, state: {isReachable: {value: false, lastChanged: "2026-12-31T10:00:00Z"}}}]);
    await page.reload();
    await expect(page.getByRole("link", {name: /^Audio\+Kamera.* cannot be reached$/})).toBeVisible();
    await expect(page.getByText(/no message yet/)).toBeVisible();

    await api.stopFailing();
    await api.fail("GET", "/device/states", 500);
    await page.reload();
    await expect(page.getByText("The controller does not answer")).toBeVisible();

    const controller = page.getByRole("switch", {name: "Controller"});
    await controller.click();
    await expect(controller).not.toBeChecked();
    await api.stopFailing();
    await page.reload();
    await expect(page.getByText("Everything is fine.")).toBeVisible();
    await expect(controller).not.toBeChecked();
    await controller.click();
    await expect(controller).toBeChecked();
    await api.expectNoViolations();
});
