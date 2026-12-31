import {expect, test} from "@playwright/test";
import {mock} from "./mock";

const CONTACT = "b7e24d9a61c34c0f9a58d3f07c12e846";
const MINUTE = 60_000;

type Report = {location: string, name: string, hasWindows: boolean, windowMinutes: number};
type Device = {type: string, locationData?: {id: string}, capabilityState?: Array<{id: string, state: Record<string, unknown> | null}>};

test("heating with an open window shows up in the room and in the comparison", async ({page, request}) => {
    const api = mock(request);
    await expect.poll(() => api.openSockets()).toBeGreaterThan(0);
    const reports: Report[] = await (await request.get("/heating-report")).json();
    const room = reports.find(({hasWindows}) => hasWindows)!;
    const {devices} = await (await request.get("/api/all")).json();
    const climate = Object.values<Device>(devices).find(({type, locationData}) => type === "VRCC" && locationData?.id === room.location)!;
    const idOf = (property: string) => climate.capabilityState!.find(({state}) => state && property in state)!.id;
    const report = (capability: string, minutesAgo: number, properties: object) => api.event({
        type: "StateChanged", namespace: "core.RWE", desc: "/desc", source: `/capability/${capability}`,
        timestamp: new Date(Date.now() - minutesAgo * MINUTE).toISOString(), properties
    });
    await report(idOf("temperature"), 200, {temperature: 17});
    await report(idOf("setpointTemperature"), 200, {setpointTemperature: 21});
    await report(CONTACT, 180, {isOpen: true});
    await report(CONTACT, 90, {isOpen: false});
    await expect.poll(async () => {
        const now: Report[] = await (await request.get("/heating-report")).json();
        return now.find(({location}) => location === room.location)?.windowMinutes;
    }).toBeGreaterThanOrEqual(80);

    await page.goto(`/ui/rooms/${room.location}`);
    await expect(page.getByText(/^Heated for 1 h 2\d min with a window open/)).toBeVisible();
    const early = page.getByRole("switch", {name: "Heat early enough"});
    await expect(page.getByText("Begins once it is known how fast the room gets warm.")).toBeVisible();
    await early.click();
    await expect(early).toBeChecked();
    await page.reload();
    await expect(early).toBeChecked();
    await early.click();
    await expect(early).not.toBeChecked();
    await page.getByRole("link", {name: "Compare all rooms"}).click();
    await expect(page.getByRole("listitem").filter({hasText: "Heated for"}).getByRole("link")).toHaveText(room.name);
    await expect(page.getByText(/^How fast the room gets warm is shown here once/).first()).toBeVisible();
    await api.expectNoViolations();
});
