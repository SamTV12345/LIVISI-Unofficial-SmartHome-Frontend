import {createDecipheriv, createECDH, hkdfSync, randomBytes} from "node:crypto";
import {createServer, type Server} from "node:http";
import {expect, test, type Page} from "@playwright/test";
import {PORTS} from "../playwright.config";
import {mock} from "./mock";

/** Stands in for the phone: its push service and the SMS provider. */
const phoneUrl = `http://127.0.0.1:${PORTS.phone}`;
const ecdh = createECDH("prime256v1");
const auth = randomBytes(16);
const publicKey = ecdh.generateKeys();
let server: Server;
let got: {path: string, headers: Record<string, unknown>, body: Buffer}[];

test.beforeAll(async () => {
    server = createServer(async (request, response) => {
        const chunks: Buffer[] = [];
        for await (const chunk of request) chunks.push(chunk as Buffer);
        got.push({path: request.url ?? "", headers: request.headers, body: Buffer.concat(chunks)});
        if (request.url === "/sms") response.end(JSON.stringify({success: "100"}));
        else response.writeHead(201).end();
    });
    await new Promise<void>((done) => server.listen(PORTS.phone, "127.0.0.1", done));
});
test.beforeEach(() => {
    got = [];
});
test.afterAll(() => server.close());

/** What a browser does with a push message, RFC 8291. */
const decrypt = (body: Buffer): string => {
    const [salt, length] = [body.subarray(0, 16), body[20]];
    const sender = body.subarray(21, 21 + length);
    const record = body.subarray(21 + length);
    const derive = (key: Buffer, salted: Buffer, info: Buffer, size: number) => Buffer.from(hkdfSync("sha256", key, salted, info, size));
    const input = derive(ecdh.computeSecret(sender), auth, Buffer.concat([Buffer.from("WebPush: info\0"), publicKey, sender]), 32);
    const cipher = createDecipheriv("aes-128-gcm",
        derive(input, salt, Buffer.from("Content-Encoding: aes128gcm\0"), 16), derive(input, salt, Buffer.from("Content-Encoding: nonce\0"), 12));
    cipher.setAuthTag(record.subarray(-16));
    const plain = Buffer.concat([cipher.update(record.subarray(0, -16)), cipher.final()]);
    expect(plain.at(-1)).toBe(2);
    return plain.subarray(0, -1).toString();
};

/** A test browser has no push service, so the subscription comes from here. The rest is the real thing. */
const withPushService = (page: Page) => page.addInitScript(({endpoint, p256dh, auth}) => {
    let subscription: unknown = null;
    PushManager.prototype.getSubscription = () => Promise.resolve(subscription as PushSubscription);
    PushManager.prototype.subscribe = (options) => {
        subscription = {
            endpoint, options, toJSON: () => ({endpoint, keys: {p256dh, auth}}),
            unsubscribe: () => {
                subscription = null;
                return Promise.resolve(true);
            }
        };
        return Promise.resolve(subscription as PushSubscription);
    };
}, {endpoint: `${phoneUrl}/push/1`, p256dh: publicKey.toString("base64url"), auth: auth.toString("base64url")});

const openPage = async (page: Page) => {
    await withPushService(page);
    await page.goto("/ui/settings/notifications");
};

const removeAll = async (page: Page) => {
    const {messages, push} = await (await page.request.get("/notifications")).json();
    for (const {id} of messages) await page.request.delete(`/notifications/messages/${id}`);
    for (const {id} of push.devices) await page.request.delete(`/notifications/push/${id}`);
};
test.afterEach(({page}) => removeAll(page));

test("a state that a scenario switches on arrives on the phone as push and as SMS", async ({page, request, context}) => {
    await context.grantPermissions(["notifications"]);
    await openPage(page);
    await page.getByRole("button", {name: "Switch on for this device"}).click();
    await expect(page.getByRole("list", {name: "Devices with push notifications"})).toContainText("(this device)");

    await page.getByLabel("API key").fill("test-key");
    await page.getByLabel("Phone numbers, separated by commas").fill("+49 151 234567");
    await page.getByRole("button", {name: "Save"}).click();
    await expect(page.getByRole("button", {name: "Send a test text message"})).toBeVisible();
    await page.reload();
    await expect(page.getByLabel("API key")).toHaveValue("");

    await page.getByRole("button", {name: "New message"}).click();
    await page.getByRole("textbox", {name: "Headline"}).fill("Urlaub");
    await page.getByRole("textbox", {name: "Text", exact: true}).fill("Schönen Urlaub!");
    await page.getByRole("combobox", {name: "Trigger"}).selectOption({label: "Urlaub"});
    await page.getByRole("checkbox", {name: "Push notification"}).check();
    await page.getByRole("checkbox", {name: "Text message"}).check();
    await page.getByRole("button", {name: "Save"}).first().click();
    await expect(page.getByRole("switch", {name: "Urlaub"})).toBeChecked();

    const [{trigger}] = (await (await request.get("/notifications")).json()).messages;
    const report = (value: boolean) => mock(request).event({
        type: "StateChanged", namespace: "VariableActuator.RWE", source: `/capability/${trigger.capability}`, timestamp: new Date().toISOString(), properties: {value}
    });
    await report(false);
    expect(got).toEqual([]);
    await report(true);
    await expect.poll(() => got.map(({path}) => path).sort()).toEqual(["/push/1", "/sms"]);

    const push = got.find(({path}) => path === "/push/1")!;
    expect(push.headers["authorization"]).toMatch(/^vapid t=/);
    expect(JSON.parse(decrypt(push.body))).toEqual({title: "Urlaub", text: "Schönen Urlaub!"});
    const sms = got.find(({path}) => path === "/sms")!;
    expect(sms.headers["x-api-key"]).toBe("test-key");
    expect(JSON.parse(sms.body.toString())).toEqual({to: "+49151234567", text: "Urlaub: Schönen Urlaub!"});
    await report(false);
});

test("a scenario switches something on and sends a message as well", async ({page, request, context}) => {
    await context.grantPermissions(["notifications"]);
    await openPage(page);
    await page.getByRole("button", {name: "Switch on for this device"}).click();
    await expect(page.getByRole("button", {name: "Send a test notification"})).toBeVisible();

    await page.goto("/ui/automation");
    await page.getByRole("button", {name: /New scenario/}).click();
    await page.getByRole("textbox", {name: "Name", exact: true}).fill("Doorbell");
    await page.getByRole("button", {name: "Create scenario"}).click();
    await expect(page).toHaveURL(/automation\/.+/);
    const scenario = page.url().split("/").pop()!;
    await page.getByRole("checkbox", {name: "Send a message as well"}).check();
    const save = page.getByRole("button", {name: "Save"});
    await save.click();
    await expect(page.getByText(/Die Nachricht ist leer/).first()).toBeVisible();
    await page.getByRole("textbox", {name: "Text of the message"}).fill("Somebody rang");
    await save.click();
    await expect(page.getByText(/saved/i).first()).toBeVisible();

    const api = mock(request);
    type Saved = {rules: {actions: {type: string, target: string, params: Record<string, {value: unknown}>}[]}[]};
    const stored = async () => await (await request.get(`/interaction/${scenario}`)).json() as Saved;
    const [first, message] = (await stored()).rules[0].actions;
    expect(first.type).not.toBe(undefined);
    expect(message).toMatchObject({type: "SwitchWithOffTimer", namespace: "VariableActuator.RWE", params: {targetState: {value: true}, switchOffTimer: {value: 10}}});
    // Its state is nothing that the user has to know about.
    const all = JSON.stringify((await (await request.get("/api/all")).json()).devices);
    expect(all).not.toContain(message.target);

    // The controller runs the scenario.
    await api.event({type: "StateChanged", namespace: "VariableActuator.RWE", source: message.target, timestamp: new Date().toISOString(), properties: {value: true}});
    await expect.poll(() => got.length).toBe(1);
    expect(JSON.parse(decrypt(got[0].body))).toEqual({title: "Doorbell", text: "Somebody rang"});

    await page.reload();
    const text = page.getByRole("textbox", {name: "Text of the message"});
    await expect(text).toHaveValue("Somebody rang");
    await text.fill("Ding dong");
    await page.getByRole("combobox", {name: "Action"}).selectOption({label: "Only send a message"});
    await save.click();
    await expect.poll(async () => (await stored()).rules[0].actions.map(({target}) => target)).toEqual([message.target]);
    await page.goto("/ui/settings/notifications");
    await expect(page.getByText("Ding dong")).toBeVisible();
    await page.getByRole("link", {name: "Open scenario Doorbell"}).click();
    await expect(page.getByRole("combobox", {name: "Action"})).toHaveValue("none");
    await api.expectNoViolations();
    await request.delete(`/interaction/${scenario}`);
});

test("the app shows a push message even though the gateway only sends it to the browser", async ({page, context, baseURL}) => {
    await context.grantPermissions(["notifications"]);
    await openPage(page);
    const devtools = await context.newCDPSession(page);
    const registered = new Promise<string>((done) => devtools.on("ServiceWorker.workerRegistrationUpdated", ({registrations}) => {
        const own = registrations.find(({scopeURL}) => scopeURL.endsWith("/ui/"));
        if (own) done(own.registrationId);
    }));
    await devtools.send("ServiceWorker.enable");
    await page.getByRole("button", {name: "Switch on for this device"}).click();
    await expect(page.getByRole("button", {name: "Send a test notification"})).toBeVisible();

    await page.getByRole("button", {name: "Send a test notification"}).click();
    await expect.poll(() => got.length).toBe(1);
    // This browser has no place to show a notification, so the worker is asked what it wanted to show.
    const [worker] = context.serviceWorkers();
    await worker.evaluate(() => {
        const scope = self as unknown as {shown: unknown[], registration: ServiceWorkerRegistration};
        scope.shown = [];
        scope.registration.showNotification = (title, options) => {
            scope.shown.push({title, body: options?.body});
            return Promise.resolve();
        };
    });
    await devtools.send("ServiceWorker.deliverPushMessage", {origin: baseURL!, registrationId: await registered, data: decrypt(got[0].body)});
    await expect.poll(() => worker.evaluate(() => (self as unknown as {shown: unknown[]}).shown)).toEqual([{title: "LIVISI", body: "This is a test. Notifications work."}]);
});

test("without the permission nothing is registered and the page says why", async ({page, request}) => {
    await page.addInitScript(() => {
        Notification.requestPermission = () => Promise.resolve("denied");
    });
    await openPage(page);
    await page.getByRole("button", {name: "Switch on for this device"}).click();
    await expect(page.getByText("The browser does not allow notifications from this page.").first()).toBeVisible();
    expect((await (await request.get("/notifications")).json()).push.devices).toEqual([]);
});
