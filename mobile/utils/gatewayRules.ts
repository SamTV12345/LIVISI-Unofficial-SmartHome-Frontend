import type {AxiosDeviceResponse} from "@/store/store";
import type {components} from "@/lib/openapi/schema";

export type RuleState = components["schemas"]["RuleStateDoc"];
type Trigger = components["schemas"]["RuleTriggerDoc"];
type Action = components["schemas"]["RuleActionDoc"];

const WEATHER = {
    temperature: {name: "Außentemperatur", unit: "°C"},
    wind: {name: "Windböen", unit: "km/h"},
    rain: {name: "Regen und Schnee", unit: "mm/h"}
} as const;

const number = (value: number) => value.toLocaleString("de-DE");

export const triggerText = (trigger: Trigger): string => {
    switch (trigger.kind) {
        case "weather": return `${WEATHER[trigger.value].name} ${trigger.above ? "über" : "unter"} ${number(trigger.limit)} ${WEATHER[trigger.value].unit}`;
        case "price_below": return `Strompreis unter ${number(trigger.cents)} Cent je kWh`;
        case "cheapest_hours": return trigger.hours === 1 ? "Günstigste Stunde des Tages" : `Günstigste ${trigger.hours} Stunden des Tages`;
        case "calendar": return `Kalendertermin mit „${trigger.text}“`;
        case "webhook": return "Aufruf von außen (Webhook)";
    }
};

export const actionText = (action: Action, home: AxiosDeviceResponse | undefined): string => {
    const device = (id: string) => home?.devices?.[id]?.config?.name ?? "Gelöschtes Gerät";
    switch (action.kind) {
        case "switch": return `${device(action.device)} ${action.on ? "einschalten" : "ausschalten"}`;
        case "temperature": return `${device(action.device)} auf ${number(action.celsius)} °C`;
        case "scenario": return `Szenario „${home?.interactions?.find(({id}) => id === action.id)?.name ?? "gelöscht"}“ starten`;
        case "message": return `Nachricht „${action.text}“ senden`;
    }
};

export const stateOf = ({rule, holds}: RuleState): {label: string, tone: "neutral" | "success"} | undefined => {
    // A call from outside is over as soon as it came.
    if (!rule.enabled || rule.trigger.kind === "webhook") {
        return undefined;
    }
    if (typeof holds !== "boolean") {
        return {label: "Noch nicht bekannt", tone: "neutral"};
    }
    return holds ? {label: "Trifft gerade zu", tone: "success"} : {label: "Trifft gerade nicht zu", tone: "neutral"};
};
