import {useState} from "react";
import {useParams} from "react-router-dom";
import {useTranslation} from "react-i18next";
import {useAllThings} from "@/app/allThings";
import {PageComponent} from "@/components/ui/PageComponent";
import {heatingToday} from "@/features/automation/heatingToday";
import {CapabilityHistory} from "@/features/devices/CapabilityHistory";
import {DeviceBoard} from "@/features/devices/DeviceBoard";
import {SetpointStepper} from "@/features/devices/controls/SetpointStepper";
import {climateOf, groupByRoom, isShown, kindOf} from "@/features/devices/deviceModel";
import {HeatingReportSection} from "@/features/rooms/HeatingReportSection";
import {HeatingPlanToday} from "@/features/rooms/HeatingPlanToday";
import {formatDegrees, formatPercent} from "@/lib/format";
import {cn} from "@/lib/utils";
import type {Device} from "@/models/Device";
import type {Interaction} from "@/models/Interaction";

const RoomClimate = ({device, interactions}: {device: Device, interactions: Interaction[]}) => {
    const {t, i18n} = useTranslation();
    const [now] = useState(() => new Date());
    const {temperature, humidity, heating} = climateOf(device);
    const plan = heatingToday(interactions, device, now);
    const state = [heating && t("ui_new.climate.heating_now"), humidity !== undefined && t("ui_new.climate.humidity_value", {value: formatPercent(humidity)})];

    const measured = device.capabilityState?.find((capability) => capability.state?.temperature)?.id;

    return <>
        <div className="grid gap-4 lg:grid-cols-2">
            <section aria-label={device.config.name} className={cn("flex flex-col justify-between gap-8 rounded-2xl p-6", heating ? "bg-heat" : "bg-surface")}>
                <div>
                    <h2 className="text-lg font-semibold tracking-tight">{device.config.name}</h2>
                    <p className={heating ? "text-ink" : "text-ink-soft"}>{state.filter(Boolean).join(", ")}</p>
                </div>
                {temperature !== undefined && <p className="text-8xl leading-none font-semibold tracking-tighter tabular-nums">{formatDegrees(temperature, i18n.language)}</p>}
                <SetpointStepper device={device}/>
            </section>
            <section className="min-w-0 rounded-2xl bg-surface p-5 md:p-6">
                <CapabilityHistory measurements={[{key: "RoomTemperature", device, capabilityId: measured, capabilityType: "RoomTemperature", property: "temperature", name: t("ui_new.common.temperature"), unit: "°C"}]} title={t("ui_new.common.temperature")}/>
            </section>
        </div>
        {plan && <HeatingPlanToday plan={plan} now={now}/>}
        <HeatingReportSection room={device.locationData?.id} plan={plan}/>
    </>;
};

/** One room: its climate, today's heating plan and its devices. */
export const RoomPage = () => {
    const {t} = useTranslation();
    const {id = ""} = useParams<{id: string}>();
    const {devices = {}, locations = [], interactions = []} = useAllThings();
    const room = locations.find((location) => location.id === id);
    const inRoom = Object.values(devices).filter((device) => isShown(device) && device.locationData?.id === id);

    return <PageComponent title={room?.config.name ?? t("ui_new.rooms.not_found")} to="/home">
        {inRoom.filter((device) => kindOf(device) === "climate").map((device) => <RoomClimate key={device.id} device={device} interactions={interactions}/>)}
        {inRoom.length > 0
            ? <DeviceBoard groups={groupByRoom(inRoom)} heading={() => t("ui_new.rooms.devices")}/>
            : <p className="rounded-2xl bg-surface p-8 text-center text-ink-soft">{t("ui_new.rooms.empty")}</p>}
    </PageComponent>;
};
