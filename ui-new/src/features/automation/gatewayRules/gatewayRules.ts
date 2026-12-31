import {newActionId} from "@/lib/api/controllerAction";
import type {components} from "@/lib/api/schema";

type Schemas = components["schemas"];
export type GatewayRule = Schemas["RuleDoc"];
export type GatewayRuleState = Schemas["RuleStateDoc"];
export type Trigger = Schemas["RuleTriggerDoc"];
export type Action = Schemas["RuleActionDoc"];
export type Sources = Schemas["RuleSourcesDoc"];
export type Candidate = Schemas["ExposureDeviceDoc"];

/** What a fresh trigger of each kind looks like, in the order in which they are offered. */
export const TRIGGERS: {[Kind in Trigger["kind"]]: Extract<Trigger, {kind: Kind}>} = {
    weather: {kind: "weather", value: "temperature", above: false, limit: 0},
    price_below: {kind: "price_below", cents: 5},
    cheapest_hours: {kind: "cheapest_hours", hours: 3},
    calendar: {kind: "calendar", text: ""},
    webhook: {kind: "webhook", secret: ""}
};

export const ACTIONS: {[Kind in Action["kind"]]: Extract<Action, {kind: Kind}>} = {
    switch: {kind: "switch", device: "", on: true},
    temperature: {kind: "temperature", device: "", celsius: 21},
    scenario: {kind: "scenario", id: ""},
    message: {kind: "message", text: "", push: true, sms: false}
};

export const WEATHER_UNITS = {temperature: "°C", wind: "km/h", rain: "mm/h"} as const;

export const newRule = (): GatewayRule => ({id: newActionId(), name: "", enabled: true, trigger: TRIGGERS.weather, actions: [ACTIONS.switch], afterwards: []});

/** The devices that can carry out an action. */
export const devicesFor = (kind: "switch" | "temperature", devices: Candidate[]): Candidate[] => {
    const abilities = kind === "switch" ? ["switch", "light"] : ["thermostat"];
    return devices.filter((device) => device.abilities.some((ability) => abilities.includes(ability)));
};

export const placeOf = ({name, room}: Candidate): string => room ? `${name} (${room})` : name;

export const secretOf = ({trigger}: GatewayRule): string | undefined => trigger.kind === "webhook" ? trigger.secret : undefined;

/** Where another program calls. */
export const webhookAddress = (secret: string): string => new URL(`/hooks/${secret}`, window.location.origin).href;
