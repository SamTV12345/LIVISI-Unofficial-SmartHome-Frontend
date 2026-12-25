import {useState} from "react";
import {createRoot, type Root} from "react-dom/client";
import {page} from "vitest/browser";
import {afterEach, beforeEach, expect, it} from "vitest";
import {i18next} from "@/language/i18n";
import type {AllThingsResponse} from "@/models/AllThings";
import type {Interaction} from "@/models/Interaction";
import {AutomationRuleEditor} from "@/features/automation/AutomationRuleEditor";
import {buildCapabilityCatalog} from "@/features/automation/capabilityCatalog";
import {buildInteractionRulesFromDrafts} from "@/features/automation/ruleDraftBuilding";
import {createRuleDraftsFromInteraction} from "@/features/automation/ruleDraftParsing";
import {TestProviders} from "@/test/renderWithProviders";

const catalog = buildCapabilityCatalog({devices: {
    w: {id: "w", product: "core.RWE", config: {name: "Window"}, capabilities: [], capabilityData: [{id: "win", type: "WindowDoorSensor", config: {name: "x"}}]},
    l: {id: "l", product: "core.RWE", config: {name: "Lamp"}, capabilities: [], capabilityData: [{id: "sw", type: "SwitchActuator", config: {name: "x"}}]}
}, locations: [], capabilities: [], messages: [], interactions: []} as unknown as AllThingsResponse);
const trigger = (source: string) => ({type: "Event", eventType: "StateChanged", source, conditions: []});
const odd = {type: "SomethingNew", params: {}};
const stored: Interaction = {id: "i", created: "", modified: "", rules: [{
    id: "r", triggers: [trigger("/capability/win"), trigger("/capability/other")], constraints: [odd],
    actions: [{type: "SetState", namespace: "core.RWE", target: "/capability/sw", params: {onState: {type: "Constant", value: true}}}]
}]};

let root: Root;
let built = () => stored.rules;
const Editor = () => {
    const [drafts, setDrafts] = useState(() => createRuleDraftsFromInteraction(stored));
    built = () => buildInteractionRulesFromDrafts(drafts, catalog);
    return <AutomationRuleEditor drafts={drafts} catalog={catalog} onChange={setDrafts}/>;
};

beforeEach(async () => {
    await i18next.changeLanguage("en");
    root = createRoot(document.body.appendChild(document.createElement("div")));
    root.render(<TestProviders><Editor/></TestProviders>);
});
afterEach(() => { root.unmount(); document.body.innerHTML = ""; });

it("says what it cannot show and keeps it while something else is changed", async () => {
    await expect.element(page.getByRole("list", {name: "Further triggers"})).toBeVisible();
    await expect.element(page.getByText(/cannot be edited here/)).toBeVisible();
    await page.getByRole("combobox", {name: "State"}).selectOptions("is closed");
    await page.getByRole("button", {name: "Check a state"}).click();
    await expect.element(page.getByRole("group", {name: "Condition 2"})).toBeVisible();
    const [rule] = built();
    expect(rule.triggers).toHaveLength(2);
    expect(rule.triggers?.[1]).toEqual(trigger("/capability/other"));
    expect(rule.constraints?.[0]).toEqual(odd);
});

it("takes out a further trigger", async () => {
    await page.getByRole("button", {name: "Remove Unknown device"}).click();
    await expect.element(page.getByRole("list", {name: "Further triggers"})).not.toBeInTheDocument();
    expect(built()[0].triggers).toEqual([trigger("/capability/win")]);
});

it("takes a condition out again", async () => {
    await page.getByRole("button", {name: "Remove condition 1"}).click();
    await expect.element(page.getByText("No condition: the rule always runs.")).toBeVisible();
    expect(built()[0].constraints).toEqual([]);
});
