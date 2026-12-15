import {Device} from "@/models/Device";
import {FC, MouseEvent, useMemo} from "react";
import {Card, CardContent, CardDescription, CardHeader, CardTitle} from "@/components/ui/Card";
import {CAPABILITY_PREFIX} from "@/lib/FieldConstants";
import {Power} from "lucide-react";
import {useNavigate} from "react-router-dom";
import {cn} from "@/lib/utils";
import {actionRequest, useAction} from "@/lib/api/openapiClient";
import {patchCapabilityState} from "@/app/allThings";
import {useTranslation} from "react-i18next";

type OnOffDeviceProps = {
    device: Device,
    showRoom: boolean
}

// Reads the first numeric state value matching one of the given keys across all capabilities (same pattern as Heatingdevice).
const readFirstNumberFromState = (device: Device, keys: string[]): number | undefined => {
    for (const capability of device.capabilityState ?? []) {
        for (const key of keys) {
            const value = capability.state?.[key]?.value;
            if (typeof value === "number") {
                return value;
            }
        }
    }
    return undefined;
};

export const OnOffDevice: FC<OnOffDeviceProps> = ({device, showRoom = false}) => {
    const navigate = useNavigate();
    const {t} = useTranslation();
    const onStateCapability = useMemo(() => {
        return (device.capabilityState ?? []).find((capability) => typeof capability.state?.onState?.value === "boolean");
    }, [device.capabilityState]);
    const onStateFromStore = onStateCapability ? Boolean(onStateCapability.state?.onState?.value) : false;

    // ponytail: exact LIVISI state key names unverified on real PSS/PSSO hardware — trying known variants, prune once confirmed
    const powerInWatt = useMemo(() => readFirstNumberFromState(device, ["powerInWatt", "powerConsumptionWatt"]), [device]);
    const energyMonthKwh = useMemo(() => readFirstNumberFromState(device, ["energyConsumptionMonthKwh", "energyPerMonthInKWh"]), [device]);

    const action = useAction();
    // While a switch is on its way the requested state is shown; afterwards the controller's one.
    const requested = action.isPending ? (action.variables.body as {params: {onState: {value: boolean}}}).params.onState.value : undefined;
    const turnedOn = requested ?? onStateFromStore;
    const pending = action.isPending;
    const error = action.isError ? t("ui_new.on_off.switch_failed") : undefined;

    const toggleState = (event: MouseEvent<HTMLButtonElement>) => {
        event.stopPropagation();
        if (!onStateCapability || pending) {
            return;
        }
        const nextValue = !turnedOn;
        action.mutate(actionRequest({
            id: onStateCapability.id,
            target: CAPABILITY_PREFIX + onStateCapability.id,
            namespace: device.product,
            type: "SetState",
            params: {
                onState: {
                    type: "Constant",
                    value: nextValue
                }
            }
        }), {
            onSuccess: () => patchCapabilityState(onStateCapability.id, {onState: nextValue})
        });
    };

    return <Card key={device.id} onClick={() => navigate('/devices/' + device.id)}>
        <CardHeader className="flex flex-row items-start gap-3">
            <div className="space-y-1">
                <CardTitle className="text-xl">{device.config.name}</CardTitle>
                {showRoom && <CardDescription>{device.locationData?.config.name}</CardDescription>}
                <span className={cn(
                    "inline-flex rounded-full border px-2 py-0.5 text-xs font-semibold",
                    turnedOn
                        ? "border-emerald-200 bg-emerald-100 text-emerald-700"
                        : "border-slate-200 bg-slate-100 text-slate-700"
                )}>
                    {turnedOn ? t("ui_new.common.on") : t("ui_new.common.off")}
                </span>
                {(powerInWatt !== undefined || energyMonthKwh !== undefined) && (
                    <div className="mt-2 flex flex-wrap gap-2">
                        {powerInWatt !== undefined && (
                            <span className="inline-flex rounded-full border border-amber-200 bg-amber-100 px-2 py-0.5 text-xs font-semibold text-amber-800">
                                {t("ui_new.on_off.power")}: {powerInWatt.toFixed(1)} W
                            </span>
                        )}
                        {energyMonthKwh !== undefined && (
                            <span className="inline-flex rounded-full border border-sky-200 bg-sky-100 px-2 py-0.5 text-xs font-semibold text-sky-800">
                                {t("ui_new.on_off.energy_month")}: {energyMonthKwh.toFixed(2)} kWh
                            </span>
                        )}
                    </div>
                )}
            </div>
            <span className="flex-1"></span>
            <button
                type="button"
                onClick={(event) => {
                    void toggleState(event);
                }}
                disabled={!onStateCapability || pending}
                className={cn(
                    "relative mt-1 inline-flex h-10 w-24 items-center rounded-full border px-1 transition",
                    turnedOn
                        ? "border-emerald-400 bg-emerald-100"
                        : "border-slate-300 bg-slate-100",
                    pending && "cursor-not-allowed opacity-70",
                    !onStateCapability && "cursor-not-allowed opacity-40"
                )}
                aria-label={turnedOn ? t("ui_new.on_off.switch_off") : t("ui_new.on_off.switch_on")}
            >
                <span
                    className={cn(
                        "absolute text-[10px] font-bold tracking-wide",
                        turnedOn ? "left-3 text-emerald-700/40" : "right-3 text-slate-500/70"
                    )}
                >
                    {turnedOn ? t("ui_new.on_off.on_upper") : t("ui_new.on_off.off_upper")}
                </span>
                <span
                    className={cn(
                        "absolute left-1 inline-flex h-8 w-8 items-center justify-center rounded-full border border-white/60 bg-white text-slate-700 shadow-sm transition-transform",
                        turnedOn && "translate-x-14 border-emerald-700 bg-emerald-600 text-white"
                    )}
                >
                    <Power size={14}/>
                </span>
            </button>
        </CardHeader>
        {error && (
            <CardContent className="pt-0">
                <div className="text-xs text-red-600">{error}</div>
            </CardContent>
        )}
    </Card>
}
