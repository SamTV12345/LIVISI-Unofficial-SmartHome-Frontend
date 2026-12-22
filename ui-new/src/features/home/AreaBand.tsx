import {useId} from "react";
import {useNavigate} from "react-router-dom";
import {useTranslation} from "react-i18next";
import {ChevronDown, DoorClosed, Lightbulb, Shield, Thermometer, ToggleLeft, Trees, Zap, type LucideIcon} from "lucide-react";
import {DeviceTile} from "@/features/devices/DeviceTile";
import {deviceLink} from "@/features/devices/useSelectedDevice";
import {ClimateRow} from "@/features/home/ClimateRow";
import type {Area} from "@/features/home/homeModel";
import {useAreaSummary} from "@/features/home/useAreaSummary";
import {UserStateRow} from "@/features/states/UserStateRow";
import {cn} from "@/lib/utils";
import type {Device} from "@/models/Device";

const ICONS: Record<Area, LucideIcon> = {
    light: Lightbulb,
    climate: Thermometer,
    security: Shield,
    doors: DoorClosed,
    outside: Trees,
    energy: Zap,
    states: ToggleLeft
};

type AreaBandProps = {
    area: Area,
    devices: Device[],
    /** Where it is on the way from blue (0) to green (1), whatever number of areas there is. */
    shade: number,
    open: boolean,
    onToggle: () => void
};

/** A part of the home in its colour. Closed it tells how things are, open it has everything to set. */
export const AreaBand = ({area, devices, shade, open, onToggle}: AreaBandProps) => {
    const {t} = useTranslation();
    const navigate = useNavigate();
    const contentId = useId();
    const Icon = ICONS[area];
    const summary = useAreaSummary(area, devices);

    return <section aria-label={t(`ui_new.area.${area}`)}>
        <h2>
            <button
                type="button" aria-expanded={open} aria-controls={contentId} onClick={onToggle}
                style={{backgroundColor: `color-mix(in oklch, var(--band-to) ${Math.round(shade * 100)}%, var(--band-from))`}}
                className="flex min-h-23 w-full items-center gap-4 px-5 py-4 text-left text-white md:gap-6 md:px-8"
            >
                <Icon size={34} strokeWidth={1.4} aria-hidden className="shrink-0"/>
                <span className="min-w-0 flex-1">
                    <span className="block text-xl font-medium">{t(`ui_new.area.${area}`)}</span>
                    <span className="block font-semibold tabular-nums">{summary}</span>
                </span>
                <ChevronDown size={24} aria-hidden className={cn("shrink-0 transition-transform", open && "rotate-180")}/>
            </button>
        </h2>
        <ul id={contentId} hidden={!open} className="divide-y bg-surface">
            {open && devices.map((device) => {
                if (area === "climate") return <ClimateRow key={device.id} device={device}/>;
                if (area === "states") return <UserStateRow key={device.id} device={device}/>;
                return <DeviceTile key={device.id} showRoom device={device} onSelect={() => void navigate(deviceLink(device.id))}/>;
            })}
        </ul>
    </section>;
};
