import {useEffect, useEffectEvent, useState} from "react";
import {subscribeToSocketMessages} from "@/app/realtime/socketMessages";
import {type InclusionOutcome, inclusionOutcome, reportsOwnInclusion} from "@/features/devices/discovery/discoveryEvents";

/** How long the controller gets to confirm a saved device, like the original app. */
export const INCLUSION_TIMEOUT_MS = 120_000;
/** A Bluetooth device that says nothing in this time has taken its PIN. */
export const PIN_TIMEOUT_MS = 60_000;

type Outcome = InclusionOutcome | "timeout";

/**
 * What the controller reports about the inclusion of a device. It listens before the device is saved, so
 * an answer that comes before the save call has returned is not missed. Every attempt (0: not saved yet)
 * has its own answer and its own time.
 */
export const useInclusionOutcome = (device: {id: string, product?: string}, attempt: number): Outcome | undefined => {
    const [reported, setReported] = useState<{attempt: number, outcome: Outcome} | undefined>(undefined);
    const checksPin = reportsOwnInclusion(device);

    const listen = useEffectEvent((message: Parameters<typeof inclusionOutcome>[0]) => {
        const outcome = inclusionOutcome(message, device.id);
        // Such a device is listed before it has checked its PIN; only its own report counts.
        if (outcome && !(checksPin && message.type.split("/").pop() === "ConfigurationChanged")) {
            setReported({attempt, outcome});
        }
    });
    useEffect(() => subscribeToSocketMessages((message) => listen(message)), []);

    useEffect(() => {
        if (attempt === 0) {
            return;
        }
        const timeout = setTimeout(
            () => setReported((current) => (current?.attempt === attempt ? current : {attempt, outcome: checksPin ? "included" : "timeout"})),
            checksPin ? PIN_TIMEOUT_MS : INCLUSION_TIMEOUT_MS
        );
        return () => clearTimeout(timeout);
    }, [attempt, checksPin]);

    return reported?.attempt === attempt ? reported.outcome : undefined;
};
