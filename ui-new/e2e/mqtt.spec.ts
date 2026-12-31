import {expect, test} from "@playwright/test";
import {Aedes} from "aedes";
import {createServer, type AddressInfo} from "node:net";
import {mock} from "./mock";

const PLUG = "3ab75667305a4db88fa62c3944fda20a";

/** A real broker, as Home Assistant would use it. */
const startBroker = async () => {
    const broker = await Aedes.createBroker({authenticate: (_client, username, password, done) => done(null, username === "sam" && password?.toString() === "geheim")});
    const kept = new Map<string, string>();
    broker.on("publish", ({topic, payload}) => kept.set(topic, payload.toString()));
    const server = createServer(broker.handle);
    await new Promise<void>((resolve) => { server.listen(0, "127.0.0.1", resolve); });
    return {
        kept,
        port: (server.address() as AddressInfo).port,
        publish: (topic: string, payload: string) => new Promise<void>((resolve, reject) => {
            broker.publish({cmd: "publish", topic, payload, qos: 0, retain: false, dup: false}, (error) => error ? reject(error) : resolve());
        }),
        stop: () => new Promise<void>((resolve) => { broker.close(() => server.close(() => resolve())); })
    };
};

test("a device is offered to a broker, switched from there and taken back", async ({page, request}) => {
    const broker = await startBroker();
    const api = mock(request);
    await api.clear();
    // A run before this one may have left the device selected.
    await request.put(`/exposure/mqtt/${PLUG}`, {data: {selected: false}});
    await request.put("/exposure/mqtt", {data: {enabled: false}});
    await page.goto("/ui/settings/mqtt");
    await page.getByRole("switch").click();
    await page.getByLabel("Address").fill("127.0.0.1");
    await page.getByLabel("Port").fill(String(broker.port));
    await page.getByLabel("User name").fill("sam");
    await page.getByLabel("Password").fill("wrong");
    await page.getByRole("button", {name: "Save"}).click();
    await expect(page.getByRole("alert")).toContainText("No connection");

    await page.getByLabel("Password").fill("geheim");
    await page.getByRole("button", {name: "Save"}).click();
    await expect(page.getByText("Connected to 127.0.0.1")).toBeVisible({timeout: 15_000});

    await page.getByRole("checkbox", {name: "Offer Audio+Kamera through MQTT"}).click();
    const announcement = `homeassistant/switch/livisi_${PLUG}/switch/config`;
    await expect.poll(() => broker.kept.get(announcement), {timeout: 15_000}).toContain(`livisi/${PLUG}/switch/set`);
    await broker.publish(`livisi/${PLUG}/switch/set`, "OFF");
    await expect.poll(async () => (await api.requestsTo("POST", "/action")).map(({body}) => body)).toMatchObject([
        {type: "SetState", params: {onState: {value: false}}}
    ]);

    await page.reload();
    await expect(page.getByLabel("Password")).toHaveAttribute("placeholder", "saved");
    await expect(page.getByLabel("Password")).toHaveValue("");
    await page.getByRole("switch").click();
    await expect.poll(() => broker.kept.get(announcement), {timeout: 15_000}).toBe("");
    await expect.poll(() => broker.kept.get("livisi/status")).toBe("offline");
    await api.expectNoViolations();
    await broker.stop();
});
