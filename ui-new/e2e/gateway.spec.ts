import {expect, test} from "@playwright/test";
import {mock} from "./mock";

test.afterEach(async ({request}) => {
    await mock(request).stopFailing();
    await mock(request).expectNoViolations();
});

test("the gateway is alive and ready", async ({request}) => {
    expect((await request.get("/health/live")).ok()).toBe(true);
    expect((await request.get("/health/ready")).ok()).toBe(true);
});

test("the root leads to the embedded UI", async ({page}) => {
    await page.goto("/");
    await expect(page).toHaveURL(/\/ui\//);
    await expect(page.locator("#root")).not.toBeEmpty();
});

test("the gateway logged in at the controller and passes its data on", async ({request}) => {
    const devices = await (await request.get("/device")).json();
    expect(Object.keys(devices)).toHaveLength(17);
    const locations = await (await request.get("/location")).json();
    expect(locations.map((l: {config: {name: string}}) => l.config.name)).toContain("Wintergarten");
    expect((await request.get("/status")).ok()).toBe(true);
    expect((await request.get("/message")).ok()).toBe(true);
    expect((await request.get("/interaction")).ok()).toBe(true);
    const token = await mock(request).requests();
    expect(token.some((r) => r.method === "POST" && r.path === "/auth/token")).toBe(true);
});

test("a location is created, renamed and deleted at the controller", async ({request}) => {
    const api = mock(request);
    const created = await request.post("/location", {data: {id: "", config: {name: "Keller", type: "Basement"}}});
    expect(created.ok()).toBe(true);
    const {id} = await created.json();

    const posts = await api.requestsTo("POST", "/location");
    expect(posts.at(-1)?.body).toMatchObject({config: {name: "Keller"}});

    const renamed = await request.put(`/location/${id}`, {data: {id, config: {name: "Vorratskeller", type: "Basement"}}});
    expect(renamed.ok()).toBe(true);
    expect((await renamed.json()).config.name).toBe("Vorratskeller");
    expect((await api.requestsTo("PUT", `/location/${id}`)).at(-1)?.body).toMatchObject({config: {name: "Vorratskeller"}});

    const deleted = await request.delete(`/location/${id}`);
    expect(deleted.ok()).toBe(true);
    expect((await api.requestsTo("DELETE", `/location/${id}`))).toHaveLength(1);
    // The controller no longer knows it.
    expect((await request.get(`/location/${id}`)).status()).toBe(502);
});

test("a controller failure is a 502, not a crash, and the gateway recovers", async ({request}) => {
    const api = mock(request);
    await api.fail("GET", "/capability/states", 500, {errorcode: 2000}, 1);
    expect((await request.get("/capability/states")).status()).toBe(502);
    expect((await request.get("/capability/states")).ok()).toBe(true);
    expect((await request.get("/health/live")).ok()).toBe(true);
});

test("an action goes to the controller as the UI sent it", async ({request}) => {
    const api = mock(request);
    await api.clear();
    const body = {id: "", type: "SetState", namespace: "core.RWE", target: "/capability/x", params: {onState: {type: "Constant", value: true}}};
    await request.post("/action", {data: body});
    const seen = await api.requestsTo("POST", "/action");
    expect(seen).toHaveLength(1);
    expect(seen[0].body).toMatchObject({type: "SetState", target: "/capability/x"});
});

test("the gateway keeps its event connection and takes it up again after a drop", async ({request}) => {
    const api = mock(request);
    await expect.poll(() => api.openSockets()).toBeGreaterThan(0);
    await api.dropSockets();
    await expect.poll(() => api.openSockets(), {timeout: 30_000}).toBeGreaterThan(0);
});

test("the admin endpoints answer", async ({request}) => {
    const stats = await (await request.get("/events/stats")).json();
    for (const status of ["pending", "processing", "done", "failed", "dead"]) expect(stats).toHaveProperty(status);
    expect((await request.get("/events/deliveries?status=dead&limit=5")).ok()).toBe(true);
});
