import {expect, test} from "@playwright/test";
import {mock} from "./mock";

const THERMOSTAT = "6a605c933cb644f79a41a072340e3573";
const HOUR = 3_600_000;

test("the gateway keeps what the controller reports, and draws it without asking the controller", async ({page, request}) => {
    const api = mock(request);
    await expect.poll(() => api.openSockets()).toBeGreaterThan(0);
    const report = (hoursAgo: number, temperature: number) => api.event({
        type: "StateChanged", namespace: "core.RWE", desc: "/desc", source: `/capability/${THERMOSTAT}`,
        timestamp: new Date(Date.now() - hoursAgo * HOUR).toISOString(), properties: {temperature}
    });
    await report(3, 18.5);
    await report(2, 21.5);

    const period = `start=${new Date(Date.now() - 4 * HOUR).toISOString()}&end=${new Date().toISOString()}`;
    await expect.poll(async () => {
        const points: Array<{value: number}> = await (await request.get(`/history?capability=${THERMOSTAT}&property=temperature&${period}`)).json();
        return points.map(({value}) => value);
    }).toEqual(expect.arrayContaining([18.5, 21.5]));

    const home = await (await request.get("/api/all")).json();
    const device = Object.values<{id: string, capabilities?: string[]}>(home.devices).find(({capabilities}) => capabilities?.includes(`/capability/${THERMOSTAT}`))!;
    await api.clear();
    await page.goto(`/ui/history/${device.id}`);
    await expect(page.locator(".apexcharts-area-series path").first()).toBeVisible();
    for (const range of ["7 days", "1 year", "10 years"]) {
        await page.getByRole("button", {name: range}).click();
        await expect(page.locator(".apexcharts-area-series path").first()).toBeVisible();
    }
    expect(await api.requestsTo("GET", "/data/capability")).toEqual([]);
    await api.expectNoViolations();
});
