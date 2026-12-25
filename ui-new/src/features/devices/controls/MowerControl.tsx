import {House, Play, Square, SquareDashed, type LucideIcon} from "lucide-react";
import {useTranslation} from "react-i18next";
import {ConfirmButton} from "@/components/ui/ConfirmButton";
import {useDeviceCommand} from "@/features/devices/controls/useDeviceCommand";
import {numberState, textState} from "@/features/devices/deviceModel";
import {mowerStatus} from "@/features/devices/deviceReadings";
import type {Device} from "@/models/Device";

type Move = "StartMowing" | "StartBorderMowing" | "StartHoming" | "Stop";

const ICONS: Record<Move, LucideIcon> = {StartMowing: Play, StartBorderMowing: SquareDashed, StartHoming: House, Stop: Square};

/** What each make can do in which state, as in the original app. */
const ALKO: Record<string, Move[]> = {
    idle: ["StartMowing", "StartHoming"], standby: ["StartMowing", "StartHoming"], working: ["Stop", "StartHoming"], homing: ["Stop"],
    idlebasestation: ["StartMowing"], charging: ["StartMowing"]
};
const STIHL: Record<string, Move[]> = {
    standby: ["StartMowing", "StartBorderMowing", "StartHoming"], working: ["StartHoming"], homing: ["StartMowing", "StartBorderMowing"],
    idlebasestation: ["StartMowing", "StartBorderMowing"], charging: ["StartMowing", "StartBorderMowing"]
};
const LOWEST_BATTERY = 25;

export const movesOf = (device: Device): Move[] => {
    const status = mowerStatus(device) ?? "";
    if (device.type !== "iMOW") {
        const subStatus = textState(device, "subStatus")?.value;
        return subStatus && subStatus.toLowerCase() !== "ready" ? [] : ALKO[status] ?? [];
    }
    const empty = (numberState(device, "batteryLevel")?.value ?? LOWEST_BATTERY) < LOWEST_BATTERY;
    return (STIHL[status] ?? []).filter((move) => !empty || move === "StartHoming");
};

export const MowerControl = ({device}: {device: Device}) => {
    const {t} = useTranslation();
    const {run, pending} = useDeviceCommand();
    const capabilityId = textState(device, "mowerStatus")?.capabilityId;
    const moves = movesOf(device);
    if (!capabilityId) return null;
    if (moves.length === 0) return <p className="text-ink-soft">{t("ui_new.device_controls.mower_none")}</p>;
    return <div className="flex flex-col gap-2">
        {moves.map((move) => {
            const Icon = ICONS[move];
            return <ConfirmButton key={move} disabled={pending} warning={t(`ui_new.device_controls.mower_${move}_warning`)} onConfirm={() => void run({capabilityId, namespace: device.product, type: move})}>
                <Icon size={18} aria-hidden/>{t(`ui_new.device_controls.mower_${move}`)}
            </ConfirmButton>;
        })}
    </div>;
};
