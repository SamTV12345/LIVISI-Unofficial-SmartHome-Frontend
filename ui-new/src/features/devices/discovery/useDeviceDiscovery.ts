import {useCallback, useEffect, useReducer, useRef} from "react";
import {subscribeToSocketMessages} from "@/app/realtime/socketMessages";
import {useAllThingsSelect} from "@/app/allThings";
import {actionRequest, useAction} from "@/lib/api/openapiClient";
import type {Device} from "@/models/Device";
import {initialDiscoveryState, reduceDiscovery} from "@/features/devices/discovery/discoveryEvents";

const SEARCH_TYPES = {start: "ActivateDeviceDiscovery", stop: "DeactivateDeviceDiscovery"} as const;

/** `crypto.randomUUID` needs a secure context; the UI also runs over plain http on a LAN. */
const newActionId = () => {
    const bytes = new Uint8Array(16);
    crypto.getRandomValues(bytes);
    return Array.from(bytes, (byte) => byte.toString(16).padStart(2, "0")).join("");
};

const findController = (devices: Record<string, Device>) =>
    Object.values(devices).find((device) => device.type === "SHCA" || device.type === "SHC");

/**
 * Searching for new devices like the original app: `ActivateDeviceDiscovery` / `DeactivateDeviceDiscovery`
 * go to the controller as actions, what it finds arrives as events (DeviceFound and friends).
 */
export const useDeviceDiscovery = () => {
    const [state, dispatch] = useReducer(reduceDiscovery, initialDiscoveryState);
    const controller = useAllThingsSelect((allThings) => findController(allThings.devices ?? {}));
    const action = useAction();
    const {mutate} = action;

    useEffect(() => subscribeToSocketMessages(dispatch), []);

    const send = useCallback((type: (typeof SEARCH_TYPES)[keyof typeof SEARCH_TYPES]) => {
        if (!controller) {
            return;
        }
        mutate(actionRequest({
            id: newActionId(),
            type,
            target: "/device/" + controller.id,
            namespace: controller.product ?? "core.RWE"
        }));
    }, [controller, mutate]);

    const searchStarted = useRef(false);
    const latestSend = useRef(send);
    latestSend.current = send;

    const start = useCallback(() => {
        searchStarted.current = true;
        send(SEARCH_TYPES.start);
    }, [send]);
    const stop = useCallback(() => {
        searchStarted.current = false;
        send(SEARCH_TYPES.stop);
    }, [send]);

    // Leaving the page ends a search that is still running; the controller would keep looking otherwise.
    useEffect(() => () => {
        if (searchStarted.current) {
            latestSend.current(SEARCH_TYPES.stop);
        }
    }, []);

    return {
        ...state,
        hasController: controller !== undefined,
        starting: action.isPending,
        error: action.isError,
        start,
        stop
    };
};
