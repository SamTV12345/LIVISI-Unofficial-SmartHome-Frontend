import {useTranslation} from "react-i18next";
import {booleanState, climateOf, isOn, kindOf, problemOf, textState, userStateCommand} from "@/features/devices/deviceModel";
import type {Area} from "@/features/home/homeModel";
import {formatDegrees} from "@/lib/format";
import type {Device} from "@/models/Device";

/** What one wants to know about a part of the home without opening it. */
export const useAreaSummary = (area: Area, devices: Device[]): string => {
    const {t, i18n} = useTranslation();
    const names = (some: Device[]) => new Intl.ListFormat(i18n.language).format(some.map((device) => device.config.name));
    const switched = () => {
        const on = devices.filter(isOn);
        return on.length === 0 ? t("ui_new.area_summary.all_off") : t("ui_new.area_summary.on", {names: names(on), count: on.length});
    };

    switch (area) {
        case "climate": {
            // A weather station or a boiler says nothing about how warm the rooms are.
            const temperatures = devices.filter((device) => kindOf(device) === "climate").flatMap((device) => climateOf(device).temperature ?? []);
            const heating = devices.filter((device) => climateOf(device).heating).length;
            if (temperatures.length === 0) return t("ui_new.area_summary.devices", {count: devices.length});
            const [coldest, warmest] = [Math.min(...temperatures), Math.max(...temperatures)].map((value) => formatDegrees(value, i18n.language));
            const range = coldest === warmest ? coldest : t("ui_new.area_summary.from_to", {from: coldest, to: warmest});
            return `${range}, ${t("ui_new.home.heating", {count: heating})}`;
        }
        case "doors": {
            const contacts = devices.filter((device) => ["contact", "garage"].includes(kindOf(device)));
            const open = contacts.filter((device) => kindOf(device) === "garage" ? textState(device, "doorState")?.value !== "closed" : booleanState(device, "isOpen")?.value);
            if (contacts.length === 0) return t("ui_new.area_summary.devices", {count: devices.length});
            return open.length === 0 ? t("ui_new.home.all_closed") : t("ui_new.home.open", {names: names(open), count: open.length});
        }
        case "security":
            return devices.some((device) => problemOf(device) === "smoke")
                ? t("ui_new.problem.smoke")
                : devices.some((device) => kindOf(device) === "smoke") ? t("ui_new.smoke_detector.no_smoke") : t("ui_new.area_summary.devices", {count: devices.length});
        case "states": {
            const active = devices.filter((device) => userStateCommand(device)?.on);
            return active.length === 0 ? t("ui_new.area_summary.none_active") : t("ui_new.area_summary.active", {names: names(active)});
        }
        default:
            return devices.some((device) => isOn(device) !== undefined) ? switched() : t("ui_new.area_summary.devices", {count: devices.length});
    }
};
