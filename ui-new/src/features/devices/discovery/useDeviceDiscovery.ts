import {useCallback, useEffect, useReducer, useRef, useState} from "react";
import {subscribeToSocketMessages} from "@/app/realtime/socketMessages";
import {useAllThingsSelect} from "@/app/allThings";
import {actionRequest, useAction} from "@/lib/api/openapiClient";
import {controllerAction, findController} from "@/lib/api/controllerAction";
import {initialDiscoveryState, reduceDiscovery} from "@/features/devices/discovery/discoveryEvents";

/** The original app says "device not found" after a minute without a result and ends the search after five. */
export const NOT_FOUND_AFTER_MS = 60_000;
export const SEARCH_LIMIT_MS = 300_000;

const SEARCH_TYPES = {start: "ActivateDeviceDiscovery", stop: "DeactivateDeviceDiscovery"} as const;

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
        mutate(actionRequest(controllerAction(controller, type)));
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

    // Like the original app, the search starts as soon as the page is open.
    const autoStarted = useRef(false);
    useEffect(() => {
        if (controller && !autoStarted.current) {
            autoStarted.current = true;
            start();
        }
    }, [controller, start]);

    // Leaving the page ends a search that is still running; the controller would keep looking otherwise.
    useEffect(() => () => {
        if (searchStarted.current) {
            latestSend.current(SEARCH_TYPES.stop);
        }
    }, []);

    const [notFound, setNotFound] = useState(false);
    const found = state.devices.length > 0;
    useEffect(() => {
        setNotFound(false);
        if (!state.active || found) {
            return;
        }
        const timer = setTimeout(() => setNotFound(true), NOT_FOUND_AFTER_MS);
        return () => clearTimeout(timer);
    }, [state.active, found]);
    useEffect(() => {
        if (!state.active) {
            return;
        }
        const timer = setTimeout(() => latestSend.current(SEARCH_TYPES.stop), SEARCH_LIMIT_MS);
        return () => clearTimeout(timer);
    }, [state.active]);

    return {
        ...state,
        notFound,
        hasController: controller !== undefined,
        starting: action.isPending,
        error: action.isError,
        start,
        stop
    };
};
