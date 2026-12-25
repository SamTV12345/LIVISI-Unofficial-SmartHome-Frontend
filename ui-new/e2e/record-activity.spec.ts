import {expect, test} from "@playwright/test";
import {mock} from "./mock";

const DEVICE = "c2f0a7b14d8e4a63b5d91e7f3a086c24";
const CAPABILITIES = ["9e6b3d50c1f247a88d2475ab60f3e91c", "1f8c5a2e7b9d4036a4e0c97d53b6f812"];

test.beforeEach(async ({request}) => mock(request).clear());

test.afterEach(async ({request}) => {
    await mock(request).stopFailing();
    for (const id of CAPABILITIES) await request.put(`/capability/${id}/config`, {data: {activityLogActive: true}});
});

test("the activity log of a device is switched off for all of its capabilities", async ({page, request}) => {
    await page.goto("/ui/devices");
    await page.getByRole("button", {name: /Bewegungsmelder Büro/}).first().click();
    await page.getByRole("button", {name: "Edit"}).click();
    const log = page.getByRole("switch", {name: "Record activity"});
    await expect(log).toBeChecked();
    await log.click();
    await expect(log).not.toBeChecked();
    await expect(log).toBeEnabled();

    for (const id of CAPABILITIES) {
        const sent = await mock(request).requestsTo("PUT", `/capability/${id}`);
        expect(sent).toHaveLength(1);
        // The controller wants the whole capability back.
        expect(sent[0].body).toMatchObject({id, device: `/device/${DEVICE}`, config: {activityLogActive: false, name: expect.any(String)}});
    }

    await page.reload();
    await page.getByRole("button", {name: /Bewegungsmelder Büro/}).first().click();
    await page.getByRole("button", {name: "Edit"}).click();
    await expect(log).not.toBeChecked();
    await mock(request).expectNoViolations();
});

test("a refusal is shown and the switch goes back", async ({page, request}) => {
    await page.goto("/ui/devices");
    await page.getByRole("button", {name: /Bewegungsmelder Büro/}).first().click();
    await page.getByRole("button", {name: "Edit"}).click();
    await mock(request).fail("PUT", `/capability/${CAPABILITIES[0]}`, 400, {errorcode: 1005, description: "no", messages: []});
    const log = page.getByRole("switch", {name: "Record activity"});
    await log.click();
    await expect(page.getByText("The recording could not be changed.", {exact: true}).first()).toBeVisible();
    await expect(log).toBeChecked();
    expect(await mock(request).requestsTo("PUT", `/capability/${CAPABILITIES[1]}`)).toEqual([]);
});
