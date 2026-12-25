import {useTranslation} from "react-i18next";
import {ModeChoice} from "@/features/devices/controls/ModeChoice";
import {Stepper} from "@/features/devices/controls/Stepper";
import {useCapabilitySetting} from "@/features/devices/controls/useCapabilitySetting";
import {useDeviceCommand} from "@/features/devices/controls/useDeviceCommand";
import {CORE_NAMESPACE} from "@/features/devices/deviceModel";
import {readingsOf} from "@/features/devices/deviceReadings";
import {formatDegrees} from "@/lib/format";
import type {Device} from "@/models/Device";

const RANGE = {min: 0, max: 30, step: 0.5};
const MODES = ["Auto", "Manual"] as const;

const Circuit = ({name, capabilityId, wished, mode}: {name: string, capabilityId: string, wished: number, mode: unknown}) => {
    const {t, i18n} = useTranslation();
    const {setState, pending} = useDeviceCommand();
    const {value, setValue} = useCapabilitySetting({
        failedText: t("ui_new.climate.save_failed"), capabilityId, namespace: CORE_NAMESPACE, property: "pointTemperature", serverValue: wished
    });
    return <section aria-label={name} className="flex flex-col gap-3">
        <h3 className="font-semibold">{name}</h3>
        <Stepper {...RANGE} value={value} onChange={setValue} labels={{less: t("ui_new.climate.colder", {room: name}), more: t("ui_new.climate.warmer", {room: name})}}>
            {t("ui_new.climate.target", {value: formatDegrees(value, i18n.language)})}
        </Stepper>
        {mode !== undefined && <ModeChoice
            title={t("ui_new.heating_mode.title")}
            modes={MODES.map((entry) => ({value: entry, label: t(`ui_new.device_controls.boiler_${entry}`)}))}
            value={mode}
            disabled={pending}
            onChoose={(next) => void setState(capabilityId, "operationMode", next)}
        />}
    </section>;
};

/** The heating circuits of a boiler, each with its own temperature and mode. */
export const BoilerControl = ({device}: {device: Device}) => {
    const {t} = useTranslation();
    const readings = readingsOf(device);
    const circuits = readings.flatMap(({capabilityId, property, value}) => property === "pointTemperature" && typeof value === "number" ? [{capabilityId, value}] : []);
    return <div className="flex flex-col gap-6">
        {circuits.map(({capabilityId, value}, index) => <Circuit
            key={capabilityId}
            name={circuits.length === 1 ? t("ui_new.device_controls.circuit_one") : t("ui_new.device_controls.circuit", {number: index + 1})}
            capabilityId={capabilityId}
            wished={value}
            mode={readings.find((entry) => entry.capabilityId === capabilityId && entry.property === "operationMode")?.value}
        />)}
    </div>;
};
