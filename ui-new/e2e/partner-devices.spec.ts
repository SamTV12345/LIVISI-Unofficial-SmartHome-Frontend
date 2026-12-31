import {expect, test, type Page} from "@playwright/test";
import {mock} from "./mock";

type Extra = {id: string, type: string, product: string, name: string, capabilities: Record<string, {type: string, state?: Record<string, unknown>, config?: Record<string, unknown>}>};

/** Adds devices to the home the gateway tells about; nothing but the list is made up. */
const withDevices = async (page: Page, extras: Extra[]) => {
    await page.route("**/api/all", async (route) => {
        const response = await route.fetch();
        const home = await response.json();
        for (const {id, type, product, name, capabilities} of extras) {
            const entries = Object.entries(capabilities);
            home.devices[id] = {
                id, type, product, manufacturer: "Partner", version: "2.0", serialNumber: `sn-${id}`, config: {name}, tags: {},
                capabilities: entries.map(([capability]) => `/capability/${capability}`),
                capabilityState: entries.filter(([, {state}]) => state).map(([capability, {state = {}}]) => ({
                    id: capability, state: Object.fromEntries(Object.entries(state).map(([key, value]) => [key, {value, lastChanged: "2026-12-25T10:00:00Z"}]))
                }))
            };
            home.capabilities.push(...entries.map(([capability, entry]) => ({id: capability, type: entry.type, device: `/device/${id}`, config: {name: "", activityLogActive: false}})));
        }
        await route.fulfill({response, json: home});
    });
    for (const [capability, {type, config = {}}] of extras.flatMap((extra) => Object.entries(extra.capabilities))) {
        await page.route(`**/capability/${capability}`, (route) => route.fulfill({json: {id: capability, type, config}}));
    }
};

const LOCK = "a1".repeat(16);
const lock = (hasPin: boolean): Extra => ({
    id: "entr", type: "ENTR", product: "ENTR.Yale", name: "Front door", capabilities: {[LOCK]: {type: "DoorLock", state: {lockState: true}, config: {hasPin}}}
});

const actions = async (api: ReturnType<typeof mock>) => (await api.requestsTo("POST", "/action")).map(({body}) => body);

test("a door lock opens with its PIN and says how many tries are left", async ({page, request}) => {
    const api = mock(request);
    await api.clear();
    await withDevices(page, [lock(true)]);
    await page.goto("/ui/devices/entr");
    await page.getByRole("button", {name: "Unlock"}).click();
    const pin = page.getByLabel("PIN code of the door lock");
    const unlock = page.getByRole("button", {name: "Unlock"});
    await pin.fill("12");
    await expect(unlock).toBeDisabled();

    // The mock knows no wrong PIN, so the driver's refusal stands in for it.
    const answer = (type: string, properties: object, resultCode = "Success") => ({type, resultCode, target: "t", namespace: "ENTR.Yale", properties});
    await page.route("**/action", async (route) => {
        const {type} = route.request().postDataJSON();
        await route.fulfill({json: type === "Unlock" ? answer(type, {error: "InvalidPin"}, "UnexpectedFailure") : answer(type, {numberOfAvailableRetries: 2})});
    });
    await pin.fill("1234");
    await unlock.click();
    await expect(page.getByRole("alert")).toHaveText("Wrong PIN. 2 attempts left.");
    await expect(pin).toHaveValue("");

    await page.unroute("**/action");
    await pin.fill("4321");
    await unlock.click();
    await expect(pin).toHaveCount(0);
    expect(await actions(api)).toMatchObject([{type: "Unlock", namespace: "ENTR.Yale", target: `/capability/${LOCK}`, params: {pin: {type: "Constant", value: "4321"}}}]);
    await api.expectNoViolations();
});

test("a door lock without a PIN asks before it opens", async ({page, request}) => {
    const api = mock(request);
    await api.clear();
    await withDevices(page, [lock(false)]);
    await page.goto("/ui/devices/entr");
    await page.getByRole("button", {name: "Unlock"}).click();
    await expect(page.getByRole("alert")).toContainText("The door will be unlocked.");
    expect(await actions(api)).toEqual([]);
    await page.getByRole("button", {name: "Unlock"}).click();
    await expect.poll(() => actions(api)).toMatchObject([{type: "Unlock", params: {}}]);
});

test("garage door, siren, mower and dishwasher get the commands of the original app", async ({page, request}) => {
    const api = mock(request);
    await api.clear();
    const id = (digit: string) => digit.repeat(32);
    await withDevices(page, [
        {id: "garage", type: "GarageDoor", product: "GarageDoor.Novoferm", name: "Garage", capabilities: {
            [id("b")]: {type: "DoorController", state: {doorState: "closed"}}, [id("c")]: {type: "OnOffSwitch", state: {lightState: false}}, [id("d")]: {type: "WifiController", state: {signalStrength: -60}}
        }},
        {id: "siren", type: "SIR", product: "CosipDevices.RWE", name: "Siren", capabilities: {[id("e")]: {type: "SirenActuator", state: {activeChannel: "None"}}}},
        {id: "mower", type: "MowerDevice", product: "Robolinho.ALKO", name: "Robolinho", capabilities: {[id("f")]: {type: "Mower", state: {mowerStatus: "WORKING", subStatus: "ready", batteryLevel: 70}}}},
        {id: "dishes", type: "Dishwasher", product: "Appliances.Miele", name: "Dishes", capabilities: {
            [id("1")]: {type: "StateSensor", state: {state: "WaitingToStart"}}, [id("2")]: {type: "StateActuator", state: {isOn: false}}
        }}
    ]);

    await page.goto("/ui/devices/garage");
    await expect(page.getByText("Closed", {exact: true})).toBeVisible();
    await page.getByRole("button", {name: "Open partly"}).click();
    await expect.poll(() => actions(api)).toHaveLength(1);
    await page.getByRole("button", {name: "Turn on the light"}).click();
    await expect.poll(() => actions(api)).toHaveLength(2);

    await page.goto("/ui/devices/siren");
    await page.getByRole("button", {name: "Sound the alarm"}).click();
    await expect(page.getByRole("alert")).toContainText("extremely loud");
    expect(await actions(api)).toHaveLength(2);
    await page.getByRole("button", {name: "Sound the alarm"}).click();
    await expect.poll(() => actions(api)).toHaveLength(3);

    await page.goto("/ui/devices/mower");
    await page.getByRole("button", {name: "Drive to the station"}).click();
    await page.getByRole("button", {name: "Drive to the station"}).click();
    await expect.poll(() => actions(api)).toHaveLength(4);

    await page.goto("/ui/devices/dishes");
    await page.getByRole("button", {name: "Start the program"}).click();
    await page.getByRole("button", {name: "Start the program"}).click();
    await expect.poll(() => actions(api)).toHaveLength(5);

    const constant = (value: unknown) => ({type: "Constant", value});
    expect(await actions(api)).toMatchObject([
        {type: "controlDoor", namespace: "GarageDoor.Novoferm", target: `/capability/${id("b")}`, params: {position: constant("openPartially")}},
        {type: "SetState", namespace: "core.RWE", target: `/capability/${id("c")}`, params: {lightState: constant(true)}},
        {type: "ActivateSiren", namespace: "CosipDevices.RWE", target: `/capability/${id("e")}`, params: {channel: constant("Alarm"), offTimer: constant(120_000)}},
        {type: "StartHoming", namespace: "Robolinho.ALKO", target: `/capability/${id("f")}`},
        {type: "SetState", namespace: "core.RWE", target: `/capability/${id("2")}`, params: {isOn: constant(true)}}
    ]);
    await api.expectNoViolations();
});

test("a camera takes a picture that can be looked at and deleted", async ({page, request}) => {
    const api = mock(request);
    await api.clear();
    const camera = "ca".repeat(16);
    await withDevices(page, [{id: "cam", type: "SmartCam", product: "Camera.Samsung", name: "Yard", capabilities: {[camera]: {type: "CameraActuator"}}}]);
    await page.goto("/ui/devices/cam");
    await expect(page.getByText("No pictures yet.")).toBeVisible();
    const pictures = page.getByRole("figure").getByRole("img");

    await page.getByRole("button", {name: "Take a new picture"}).click();
    await expect(pictures).toBeVisible();
    // The picture really is one: the browser could decode it.
    await expect.poll(() => pictures.evaluate((image: HTMLImageElement) => image.naturalWidth)).toBeGreaterThan(0);
    await page.getByRole("button", {name: "Take a new picture"}).click();
    await expect(page.getByRole("list", {name: "Pictures"}).getByRole("button")).toHaveCount(2);
    expect(await actions(api)).toMatchObject([{type: "TakeSnapshot", namespace: "Camera.Samsung", target: `/capability/${camera}`}, {type: "TakeSnapshot"}]);

    for (const left of [1, 0]) {
        await page.getByRole("button", {name: "Delete the picture"}).click();
        await page.getByRole("button", {name: "Delete the picture"}).click();
        await expect(page.getByRole("figure")).toHaveCount(left);
        if (left > 0) await expect(page.getByRole("list", {name: "Pictures"})).toHaveCount(0);
    }
    await expect(page.getByText("No pictures yet.")).toBeVisible();
    await api.expectNoViolations();
});

test("the histories of two devices are compared in one chart, and the address keeps the comparison", async ({page, request}) => {
    const api = mock(request);
    await api.clear();
    await withDevices(page, [
        {id: "inside", type: "IndoorModule", product: "WeatherStation.Netatmo", name: "Inside", capabilities: {
            ["3".repeat(32)]: {type: "TemperatureSensor", state: {temperature: 21}}, ["4".repeat(32)]: {type: "CarbonDioxideSensor", state: {carbonDioxideLevel: 800}}
        }},
        {id: "outside", type: "OutdoorModule", product: "WeatherStation.Netatmo", name: "Outside", capabilities: {
            ["5".repeat(32)]: {type: "TemperatureSensor", state: {temperature: 3}}, ["6".repeat(32)]: {type: "HumiditySensor", state: {humidity: 80}}
        }}
    ]);
    // The gateway knows nothing of these devices.
    const asked = new Set<string | null>();
    await page.route("**/history?*", (route) => {
        const query = new URL(route.request().url()).searchParams;
        asked.add(query.get("capability"));
        return route.fulfill({json: [{time: query.get("start"), value: 20}, {time: query.get("end"), value: 21}]});
    });
    await page.goto("/ui/history/inside");
    const compare = page.getByLabel("Compare with");
    await compare.selectOption({label: "Outside: Outside temperature"});
    await compare.selectOption({label: "Outside: Air humidity"});
    // Two units are on the axes already, so the third one is no longer offered.
    await expect(compare.getByRole("option", {name: "Inside: CO₂"})).toHaveCount(0);
    await expect(page.locator(".apexcharts-legend-series")).toHaveCount(3);

    await page.reload();
    await expect(page.locator(".apexcharts-legend-series")).toHaveCount(3);
    await page.getByRole("button", {name: "Remove Outside: Air humidity"}).click();
    await expect(page.locator(".apexcharts-legend-series")).toHaveCount(2);

    expect(asked).toEqual(new Set(["3".repeat(32), "5".repeat(32), "6".repeat(32)]));
    await api.expectNoViolations();
});

test("a meter shows its energy by day with the costs, and keeps it when the controller forgets it", async ({page, request}) => {
    const api = mock(request);
    await api.clear();
    await withDevices(page, [{id: "meter", type: "SmartMeter", product: "PowerControl.RWE", name: "Meter", capabilities: {
        ["7".repeat(32)]: {type: "PowerConsumptionSensor", state: {powerConsumptionWatt: 240}}, ["8".repeat(32)]: {type: "EnergyConsumptionSensor", state: {energyConsumptionDayKWh: 3}}
    }}]);
    await page.goto("/ui/history/meter");
    const ranges = page.getByRole("group", {name: "Period"}).getByRole("button");
    await expect(ranges).toHaveText(["1 h", "4 h", "24 h", "7 days", "30 days", "1 year", "10 years"]);
    await page.getByRole("button", {name: "4 h", exact: true}).click();
    await expect(page.locator(".apexcharts-line-series, .apexcharts-area-series").first()).toBeVisible();

    await page.getByRole("combobox", {name: "Measurement", exact: true}).selectOption({label: "Purchased energy"});
    await expect(ranges).toHaveText(["24 h", "7 days", "30 days", "1 year", "10 years"]);
    await page.getByRole("button", {name: "30 days"}).click();
    await expect(page.locator(".apexcharts-bar-area")).toHaveCount(3);
    // Two tariffs on each of three days.
    await expect(page.getByText("Purchased energy in euros: €4.05")).toBeVisible();

    const [asked] = (await api.requestsTo("GET", "/data/utility/energy/supply")).slice(-1).map(({query}) => new URLSearchParams(query ?? ""));
    expect(Object.fromEntries(asked)).toMatchObject({meterid: "sn-meter", aggregation: "day", page: "1", pagesize: "500"});

    await api.fail("GET", "/data/utility/energy/supply", 404);
    await page.getByRole("button", {name: "24 h", exact: true}).click();
    await page.reload();
    await page.getByRole("combobox", {name: "Measurement", exact: true}).selectOption({label: "Purchased energy"});
    await page.getByRole("button", {name: "30 days"}).click();
    await expect(page.locator(".apexcharts-bar-area")).toHaveCount(3);
    await expect(page.getByText("Purchased energy in euros: €4.05")).toBeVisible();
    // Nobody has asked for the years yet.
    await page.getByRole("button", {name: "10 years"}).click();
    await expect(page.getByText("No history for: Purchased energy")).toBeVisible();
    await api.stopFailing();
    await api.expectNoViolations();
});
