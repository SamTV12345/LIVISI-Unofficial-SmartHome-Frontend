import {expect, test} from "@playwright/test";
import {mock} from "./mock";

test("a state of one's own is created, switched, renamed and deleted", async ({page, request}) => {
    const api = mock(request);
    await api.clear();
    await page.goto("/ui/states");
    await page.getByRole("textbox", {name: "Name"}).fill("Guests");
    await page.getByRole("button", {name: "Create state"}).click();

    const toggle = page.getByRole("switch", {name: /Guests/});
    await expect(toggle).toBeEnabled();
    const [created] = await api.requestsTo("POST", "/device");
    const {id} = created.body as {id: string};
    expect(id).toMatch(/^[0-9a-f]{32}$/);
    expect(created.body).toEqual({
        id, serialNumber: id, manufacturer: "RWE", type: "VariableActuator", version: "2.0", product: "VariableActuator.RWE",
        config: {name: "Guests", protocolId: "Virtual"}
    });

    await toggle.click();
    await expect(toggle).toBeChecked();
    expect((await api.requestsTo("POST", "/action")).pop()?.body).toMatchObject({type: "SetState", params: {value: {type: "Constant", value: true}}});

    await page.getByRole("button", {name: "Edit Guests"}).click();
    const row = page.getByRole("listitem").filter({has: page.getByRole("button", {name: "Edit Guests"})});
    await row.getByRole("textbox", {name: "Name"}).fill("Visitors");
    await row.getByRole("button", {name: "Save"}).click();
    await expect(page.getByRole("switch", {name: /Visitors/})).toBeVisible();
    expect((await api.requestsTo("PUT", `/device/${id}`))[0].body).toMatchObject({id, config: {name: "Visitors"}});

    await page.getByRole("button", {name: "Edit Visitors"}).click();
    await page.getByRole("button", {name: "Delete state"}).click();
    expect(await api.requestsTo("DELETE", `/device/${id}`)).toEqual([]);
    await page.getByRole("button", {name: "Delete permanently"}).or(page.getByRole("button", {name: "Remove permanently"})).click();
    await expect(page.getByRole("switch", {name: /Visitors/})).toHaveCount(0);
    expect(await api.requestsTo("DELETE", `/device/${id}`)).toHaveLength(1);
    await api.expectNoViolations();
});

test("the two states of the controller can be switched, but not removed", async ({page}) => {
    await page.goto("/ui/states");
    await expect(page.getByRole("switch", {name: /Urlaub/})).toBeVisible();
    await expect(page.getByRole("button", {name: "Edit Urlaub"})).toHaveCount(0);
});
