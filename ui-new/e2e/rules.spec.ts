import {expect, test, type APIRequestContext, type Page} from "@playwright/test";
import {mock} from "./mock";

const WINDOW = "/capability/b7e24d9a61c34c0f9a58d3f07c12e846";
const CLIMATE = "/capability/c9e2c74c7ecc44aab02dbad0f93b7058";
const CALENDAR = "/capability/74a80bc401bf4107b4b02c4900447f1b";
const ROOM = "bdc7d99c4f7c4a27b51205524597f1ad";
const constant = (value: unknown) => ({type: "Constant", value});

type Rule = {id: string, conditionsEvaluationDelay?: number, triggers: any[], constraints: any[], actions: any[]};
type Scenario = {id: string, name: string, freezeTime: number, rules: Rule[], tags: Record<string, string>};

const names: string[] = [];

/** Creates a scenario in the browser and returns its id, which is in the address of the editor. */
const create = async (page: Page, name: string, template?: string, room?: string) => {
    names.push(name);
    await page.goto("/ui/automation");
    await page.getByRole("button", {name: "New scenario"}).click();
    await page.getByRole("textbox", {name: "Name", exact: true}).fill(name);
    if (template) await page.getByRole("combobox", {name: "Template"}).selectOption({label: template});
    if (room) await page.getByRole("combobox", {name: "Room"}).selectOption({label: room});
    await page.getByRole("button", {name: "Create scenario"}).click();
    await expect(page).toHaveURL(/\/automation\/created-interaction-\d+$/);
    return page.url().split("/").pop()!;
};

const save = async (page: Page, request: APIRequestContext, id: string): Promise<Scenario> => {
    const api = mock(request);
    const before = (await api.requestsTo("PUT", `/interaction/${id}`)).length;
    await page.getByRole("button", {name: "Save"}).click();
    await expect.poll(async () => (await api.requestsTo("PUT", `/interaction/${id}`)).length).toBe(before + 1);
    await expect(page.getByText("Scenario saved.", {exact: true}).first()).toBeVisible();
    return (await api.requestsTo("PUT", `/interaction/${id}`)).pop()!.body as Scenario;
};

test.beforeEach(async ({request}) => mock(request).clear());

test.afterEach(async ({request}) => {
    await mock(request).expectNoViolations();
    for (const scenario of await (await request.get("/interaction")).json() as Scenario[]) {
        if (names.includes(scenario.name)) await request.delete(`/interaction/${scenario.id}`);
    }
});

test("a rule reacts to a window, waits and asks for the state and the time", async ({page, request}) => {
    const id = await create(page, "Window left open");

    await page.getByRole("combobox", {name: "Trigger"}).selectOption("state");
    await page.getByRole("combobox", {name: "Source"}).selectOption({label: "Fenster Garten · Schlafzimmer Samuel"});
    await expect(page.getByRole("combobox", {name: "State"})).toHaveValue("true");

    await page.getByRole("button", {name: "Check a state"}).click();
    const first = page.getByRole("group", {name: "Condition 1"});
    await first.getByRole("combobox", {name: "Sensor or device"}).selectOption({label: "Fenster Garten · Schlafzimmer Samuel"});
    await expect(first.getByRole("combobox", {name: "State"}).locator("option:checked")).toHaveText("is open");

    await page.getByRole("button", {name: "Check the time"}).click();
    const second = page.getByRole("group", {name: "Condition 2"});
    await second.getByLabel("From").fill("21:30");
    await second.getByLabel("Until").fill("06:15");

    await page.getByLabel("Waiting time", {exact: true}).fill("10");
    await page.getByLabel("Pause after running", {exact: true}).fill("2");
    await page.getByRole("combobox", {name: "Unit for Pause after running"}).selectOption("h");

    const sent = await save(page, request, id);
    const [rule] = sent.rules;
    expect(sent.freezeTime).toBe(7200);
    expect(rule.id).toMatch(/^[0-9a-f]{32}$/);
    expect(rule.conditionsEvaluationDelay).toBe(600);
    expect(rule.triggers).toEqual([{
        type: "Event", eventType: "StateChanged", source: WINDOW,
        conditions: [{type: "Equal", params: {leftOp: {type: "GetEventProperty", params: {eventPropertyName: constant("isOpen")}}, rightOp: constant(true)}}]
    }]);
    expect(rule.constraints[0]).toEqual({
        type: "Equal",
        params: {leftOp: {type: "GetEntityStateProperty", params: {entityId: constant(WINDOW), targetPropertyName: constant("isOpen")}}, rightOp: constant(true)}
    });
    const spans = rule.constraints[1].params.leftOp.params.operand_2.params;
    expect([spans.operand_1, spans.operand_2].map(({params}: any) => [params.leftOp.value, params.rightOp.value])).toEqual([[1290, 1440], [0, 375]]);

    // The gateway hands out what the controller stored, and the editor shows it again.
    await page.reload();
    await expect(page.getByRole("combobox", {name: "Trigger"})).toHaveValue("state");
    await expect(page.getByLabel("Waiting time", {exact: true})).toHaveValue("10");
    await expect(page.getByLabel("Pause after running", {exact: true})).toHaveValue("2");
    await expect(page.getByRole("group", {name: "Condition 2"}).getByLabel("From")).toHaveValue("21:30");
    expect((await save(page, request, id)).rules).toEqual(sent.rules);
});

test("a rule reacts to a temperature and sets the heating of a room", async ({page, request}) => {
    const id = await create(page, "Cold bedroom");
    await page.getByRole("combobox", {name: "Trigger"}).selectOption("state");
    await page.getByRole("combobox", {name: "Source"}).selectOption({label: "Temperature: Raumklima · Schlafzimmer Samuel"});
    await page.getByRole("combobox", {name: "State"}).selectOption({label: "lies between"});

    // An unfinished rule is named and not sent.
    await page.getByLabel("To (°C)").fill("");
    await page.getByRole("button", {name: "Save"}).click();
    await expect(page.getByText(/fehlt eine Zahl/).first()).toBeVisible();
    expect(await mock(request).requestsTo("PUT", `/interaction/${id}`)).toEqual([]);

    await page.getByLabel("From (°C)").fill("14.5");
    await page.getByLabel("To (°C)").fill("17");
    await page.getByRole("combobox", {name: "Action"}).selectOption({label: "Set temperature"});
    await page.getByRole("combobox", {name: "Target"}).selectOption({label: "Raumklima (Room Setpoint) · Schlafzimmer Samuel"});

    const [rule] = (await save(page, request, id)).rules;
    expect(rule.triggers[0].conditions.map((c: any) => [c.type, c.params.rightOp.value])).toEqual([["Greater", 14.5], ["Less", 17]]);
    expect(rule.actions).toEqual([{type: "SetState", namespace: "core.RWE", target: CLIMATE, params: {setpointTemperature: constant(20)}}]);

    await page.reload();
    await expect(page.getByLabel("From (°C)")).toHaveValue("14.5");
    await expect(page.getByRole("combobox", {name: "Action"})).toHaveValue("setpoint");
});

test("window reduction is set up for a room and can be changed", async ({page, request}) => {
    const id = await create(page, "Bedroom airing", "Window reduction", "Schlafzimmer Samuel");

    const [created] = await mock(request).requestsTo("POST", "/interaction");
    const {rules, tags} = created.body as Scenario;
    expect(tags).toMatchObject({scenarioTemplateId: "WindowReduction", locationId: ROOM, category: "ClimateId"});
    expect(rules).toHaveLength(2);
    expect(rules.map((rule) => rule.triggers.map((trigger) => trigger.source))).toEqual([[WINDOW], [WINDOW]]);
    expect(rules.map((rule) => [rule.actions[0].target, rule.actions[0].params.windowReductionActive.value])).toEqual([[CLIMATE, true], [CLIMATE, false]]);
    expect(rules[1].constraints[0].params.rightOp.value).toBe(false);

    const garden = page.getByRole("checkbox", {name: "Fenster Garten"});
    await expect(garden).toBeChecked();
    await expect(page.getByRole("checkbox", {name: "Schlafzimmer Samuel"})).toBeChecked();
    await garden.uncheck();
    await page.getByRole("button", {name: "Save"}).click();
    await expect(page.getByText("Please choose at least one window and one heating.")).toBeVisible();
    expect(await mock(request).requestsTo("PUT", `/interaction/${id}`)).toEqual([]);

    await garden.check();
    expect((await save(page, request, id)).rules.map((rule) => rule.id)).toEqual(rules.map((rule) => rule.id));

    // The room has its window reduction now, so no second one is offered.
    await page.goto("/ui/automation");
    await expect(page.getByText("Bedroom airing").first()).toBeVisible();
    await page.getByRole("button", {name: "New scenario"}).click();
    await expect(page.getByRole("combobox", {name: "Template"}).locator("option", {hasText: "Heating plan"})).toHaveCount(1);
    await expect(page.getByRole("combobox", {name: "Template"}).locator("option", {hasText: "Window reduction"})).toHaveCount(0);
});

test("a heating plan is created for a room and divided into single days", async ({page, request}) => {
    const id = await create(page, "Bedroom plan", "Heating plan for a room", "Schlafzimmer Samuel");
    await expect(page.getByRole("combobox", {name: "How the days are divided"})).toHaveValue("weekend");
    await page.getByRole("combobox", {name: "How the days are divided"}).selectOption({label: "Each day on its own"});

    const sent = await save(page, request, id);
    expect(sent.tags).toMatchObject({scenarioTemplateId: "HeatingRoom", baseTemperatureId_2: "18", baseTemperatureId_1: "18"});
    expect(sent.tags).not.toHaveProperty("baseTemperatureId_62");
    expect(sent.rules).toHaveLength(21);
    expect(new Set(sent.rules.map((rule) => rule.id)).size).toBe(21);
    const saturday = sent.rules.filter((rule) => rule.triggers[0].properties.dayOfWeek === 64);
    expect(saturday.map((rule) => [rule.triggers[0].properties.startTime, rule.actions[0].params.setpointTemperature.value]))
        .toEqual([["00:00:00", 18], ["08:00:00", 21], ["22:00:00", 18]]);
    expect(saturday[0].triggers[0]).toMatchObject({type: "Custom", subtype: "WeeklyTrigger", source: CALENDAR});
    expect(saturday[0].actions[0].target).toBe(CLIMATE);

    await page.reload();
    await expect(page.getByRole("combobox", {name: "How the days are divided"})).toHaveValue("single");
});

test("the light goes on when somebody moves", async ({page, request}) => {
    await create(page, "Office light", "Light on motion (3 minutes)");
    const [created] = await mock(request).requestsTo("POST", "/interaction");
    const [rule] = (created.body as Scenario).rules;
    expect(rule.triggers).toEqual([{type: "Event", eventType: "MotionDetected", source: "/capability/9e6b3d50c1f247a88d2475ab60f3e91c",
        conditions: [{type: "Less", params: {leftOp: {type: "GetEventProperty", params: {eventPropertyName: constant("luminance")}}, rightOp: constant(50)}}]}]);
    expect(rule.actions[0]).toMatchObject({type: "SwitchOnWithOffTimer", params: {switchOffDelayTime: constant(1800)}});
    // The plug counts in tenths of a second, the user does not.
    await expect(page.getByLabel("Timer in seconds")).toHaveValue("180");
    await expect(page.getByLabel("Brightness below (%)")).toHaveValue("50");
});

test("shutters open in the morning and close after sunset", async ({page, request}) => {
    const id = await create(page, "Office shutters", "Shutters up in the morning (07:00), down in the evening");
    await expect(page.getByRole("combobox", {name: "Action"}).first()).toHaveValue("shutter");
    // The evening one stops above the sill.
    await page.getByRole("slider").last().press("ArrowRight");
    const {rules} = await save(page, request, id);
    expect(rules.map((rule) => rule.triggers[0].subtype)).toEqual(["WeeklyTrigger", "Sunset"]);
    expect(rules.map((rule) => rule.actions[0])).toMatchObject([100, 1].map((value) => ({
        type: "SetStateWithBehavior", namespace: "CosipDevices.RWE", target: "/capability/7ad3f9c06e5b41d2b8a7140e92cf653d",
        params: {shutterLevel: constant(value), stepDriveTime: constant(100), shutterControlBehavior: constant("Normal")}
    })));
});

test("presence is simulated with chosen lights and times", async ({page, request}) => {
    const id = await create(page, "Away", "Simulate presence");
    const plug = page.getByRole("checkbox", {name: "PC · Büro"});
    await plug.check();
    await page.getByRole("checkbox", {name: "Audio+Kamera · Büro"}).uncheck();
    await page.getByRole("group", {name: "In the evening"}).getByLabel("Until").fill("17:00");
    await page.getByRole("button", {name: "Save"}).click();
    await expect(page.getByText("A span has to end after it has begun.")).toBeVisible();
    await page.getByRole("group", {name: "In the evening"}).getByLabel("Until").fill("22:30");

    const sent = await save(page, request, id);
    expect(sent.tags).toMatchObject({scenarioTemplateId: "VirtualResident", category: "SecurityId"});
    const [on, off] = sent.rules;
    expect(sent.rules).toHaveLength(2);
    expect(on.triggers.map((trigger) => [trigger.subtype, trigger.properties.startTime, trigger.properties.endTime]))
        .toEqual([["Initiator", "06:00:00", "08:00:00"], ["Initiator", "18:00:00", "22:30:00"]]);
    expect(off.triggers.map((trigger) => trigger.properties.masterTriggerId)).toEqual(on.triggers.map((trigger) => trigger.properties.id));
    expect([on, off].map((rule) => [rule.actions[0].target, rule.actions[0].params.onState.value]))
        .toEqual([["/capability/05afedf563864236b8625d9fb75f6d14", true], ["/capability/05afedf563864236b8625d9fb75f6d14", false]]);

    await page.reload();
    await expect(plug).toBeChecked();
    await expect(page.getByRole("group", {name: "In the evening"}).getByLabel("Until")).toHaveValue("22:30");
});

test("the heating is turned down on holiday, and a room can be left out", async ({page, request}) => {
    const id = await create(page, "Holiday", "Turn the heating down on holiday (14 °C)");
    await expect(page.getByRole("list", {name: "Further actions"}).getByRole("listitem")).toHaveCount(3);
    await page.getByRole("list", {name: "Further actions"}).getByRole("button").last().click();
    const [rule] = (await save(page, request, id)).rules;
    expect(rule.actions).toHaveLength(3);
    expect(rule.actions.every((action) => action.params.setpointTemperature.value === 14)).toBe(true);
    // The state itself and any change in one of the four rooms.
    expect(rule.triggers).toHaveLength(5);
    expect(rule.constraints[0].params.rightOp).toEqual(constant(true));
});

test("mould protection compares a room with a sensor outside", async ({page, request}) => {
    // The mock controller has no weather station.
    await page.route("**/capability", async (route) => route.fallback());
    await page.route("**/api/all", async (route) => {
        const response = await route.fetch();
        const all = await response.json();
        all.devices.weather = {id: "weather", type: "OutdoorModule", product: "WeatherStation.Netatmo", manufacturer: "Netatmo", version: "2.0", serialNumber: "w", config: {name: "Balcony"}, capabilities: ["/capability/wt", "/capability/wh"]};
        all.capabilities.push({id: "wt", type: "TemperatureSensor", device: "/device/weather", config: {name: "t"}}, {id: "wh", type: "HumiditySensor", device: "/device/weather", config: {name: "h"}});
        await route.fulfill({response, json: all});
    });
    const id = await create(page, "Dry bedroom", "Mould protection");
    await page.getByRole("combobox", {name: "Room"}).selectOption({label: "Raumklima · Schlafzimmer Samuel"});
    await expect(page.getByRole("combobox", {name: "Sensor outside"}).locator("option:checked")).toHaveText("Balcony");
    await page.getByRole("combobox", {name: "What is switched on"}).selectOption({label: "PC · Büro"});
    const sent = await save(page, request, id);
    expect(sent.tags).toMatchObject({scenarioTemplateId: "MouldProtection", vrccOutDoorId: "weather", vrccInDoorId: "9f1acd5a8f2a48aea35c8ce70474dde5"});
    expect(sent.rules[0].triggers.map((trigger) => trigger.source)).toContain("/capability/wt");
    expect(sent.rules[0].actions[0]).toMatchObject({target: "/capability/05afedf563864236b8625d9fb75f6d14", params: {onState: {type: "Or"}}});
});
