import {expect, test} from "@playwright/test";
import {mock} from "./mock";

const constant = (value: unknown) => ({type: "Constant", value});

test("the controller gets another time zone and is restarted only when asked twice", async ({page, request}) => {
    const api = mock(request);
    await api.clear();
    await page.goto("/ui/settings");
    await page.getByRole("link", {name: /Update, time zone and restart/}).click();
    await expect(page.getByText("Installed: 1.2-44.498")).toBeVisible();
    await expect(page.getByText("The controller reports no new update.")).toBeVisible();

    const zone = page.getByRole("combobox", {name: "Time zone"});
    await expect(zone).toHaveValue("W. Europe Standard Time");
    await zone.selectOption("GMT Standard Time");
    await page.getByRole("button", {name: "Save"}).click();
    await expect(page.getByText("Saved.")).toBeVisible();

    await page.getByRole("button", {name: "Restart the controller"}).click();
    await expect(page.getByText(/no scenario runs and no device can be switched/)).toBeVisible();
    const actions = async () => (await api.requestsTo("POST", "/action")).map(({body}) => body as {type: string, params: object, target: string});
    expect(await actions()).toHaveLength(1);
    await page.getByRole("button", {name: "Restart the controller"}).click();
    await expect(page.getByText(/The controller is restarting/)).toBeVisible();

    const [timeZone, restart] = await actions();
    expect(timeZone).toMatchObject({type: "SetTimeZone", target: "/device/00000000000000000000000000000000", params: {timeZone: constant("GMT Standard Time")}});
    expect(restart).toMatchObject({type: "Restart"});
    await api.expectNoViolations();
});

test("an update that the controller offers is started", async ({page, request}) => {
    await page.route("**/device/states", async (route) => {
        const response = await route.fetch();
        const states = (await response.json()).filter(({id}: {id: string}) => !/^0+$/.test(id));
        await route.fulfill({response, json: [...states, {id: "0".repeat(32), state: {updateAvailable: {value: "1.2-45.001", lastChanged: ""}}}]});
    });
    const api = mock(request);
    await api.clear();
    await page.goto("/ui/settings/controller");
    await page.getByRole("button", {name: "Update to 1.2-45.001"}).click();
    await page.getByRole("button", {name: "Update to 1.2-45.001"}).click();
    await expect(page.getByText(/The update has started/)).toBeVisible();
    expect((await api.requestsTo("POST", "/action"))[0].body).toMatchObject({type: "TriggerSoftwareUpdate", params: {shcUpdateAction: constant("Update")}});
});

test("the Wi-Fi is deleted while the controller hangs on the cable", async ({page, request}) => {
    const api = mock(request);
    await api.clear();
    await page.goto("/ui/settings/wlan");
    await page.getByRole("button", {name: "Delete Wi-Fi"}).click();
    await page.getByRole("button", {name: "Delete Wi-Fi"}).click();
    await expect(page.getByText("The Wi-Fi network was deleted.")).toBeVisible();
    expect((await api.requestsTo("POST", "/action"))[0].body).toMatchObject({type: "ForgetActiveNetwork", params: {}});
});

test("the home is found by the position of the device", async ({page, request, context}) => {
    await context.grantPermissions(["geolocation"]);
    await context.setGeolocation({latitude: 49.27812, longitude: 6.80123});
    const api = mock(request);
    await api.clear();
    await page.goto("/ui/settings/general");
    const location = page.getByLabel(/^Location/);
    await expect(location).toHaveValue("49.2,6.7");
    await location.fill("Bous");
    await expect(page.getByRole("button", {name: "Save"})).toBeDisabled();
    await page.getByRole("button", {name: "Use my location"}).click();
    await expect(location).toHaveValue("49.28,6.80");
    await page.getByRole("button", {name: "Save"}).click();
    await expect(page.getByText("Saved.")).toBeVisible();
    expect((await api.requestsTo("PUT", "/home/setup"))[0].body).toMatchObject({config: {geoLocation: "49.28,6.80", postCode: "66359"}});
});
