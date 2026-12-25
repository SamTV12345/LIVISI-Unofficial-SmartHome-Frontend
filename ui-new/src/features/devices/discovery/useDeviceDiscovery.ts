import {useCallback, useEffect, useReducer, useRef, useState} from "react";
import {subscribeToSocketMessages} from "@/app/realtime/socketMessages";
import {useAllThingsSelect} from "@/app/allThings";
import {actionRequest, useAction} from "@/lib/api/openapiClient";
import {controllerAction, findController} from "@/lib/api/controllerAction";
import {type DetectedDevice, initialDiscoveryState, reduceDiscovery} from "@/features/devices/discovery/discoveryEvents";

/** The original app says "device not found" after a minute without a result and ends the search after five. */
export const NOT_FOUND_AFTER_MS = 60_000;
export const SEARCH_LIMIT_MS = 300_000;

type SearchAction = "ActivateDeviceDiscovery" | "DeactivateDeviceDiscovery";

type DiscoveryOptions = {
    /** The search runs while the list is on the screen: it starts with it and ends when it is left. */
    enabled: boolean,
    /** False while it is not known yet what to search for. */
    ready: boolean,
    /** The search looks only for devices of this product (`Camera.Samsung/2.0`). */
    product?: string,
    /** Which of the found devices count as a result. */
    isWanted: (device: DetectedDevice) => boolean,
    /** Keep the controller searching while the page says what to try when nothing was found. */
    searchOnWhenNotFound: boolean
};

/**
 * Searching for new devices like the original app: `ActivateDeviceDiscovery` / `DeactivateDeviceDiscovery`
 * go to the controller as actions, what it finds arrives as events (DeviceFound and friends).
 */
export const useDeviceDiscovery = ({enabled, ready, product, isWanted, searchOnWhenNotFound}: DiscoveryOptions) => {
    const [state, dispatch] = useReducer(reduceDiscovery, initialDiscoveryState);
    const controller = useAllThingsSelect((allThings) => findController(allThings.devices ?? {}));
    const {mutateAsync, error} = useAction({failed: false});
    const [run, setRun] = useState(0);
    const [searching, setSearching] = useState(false);
    const [notFound, setNotFound] = useState(false);
    const devices = state.devices.filter(isWanted);
    const found = devices.length > 0;

    useEffect(() => subscribeToSocketMessages(dispatch), []);

    // One after the other: a "stop" that overtakes the "start" after it would end the new search.
    const queue = useRef<Promise<unknown>>(Promise.resolve());
    const controllerRef = useRef(controller);
    controllerRef.current = controller;
    const send = useCallback((type: SearchAction) => {
        queue.current = queue.current.then(async () => {
            if (controllerRef.current) {
                await mutateAsync(actionRequest({
                    ...controllerAction(controllerRef.current, type),
                    params: product && type === "ActivateDeviceDiscovery" ? {product: {type: "Constant", value: "/product/" + product}} : {}
                }));
            }
        }).catch(() => undefined);
    }, [mutateAsync, product]);

    const controllerId = controller?.id;
    useEffect(() => {
        if (!enabled || !ready || !controllerId) {
            return;
        }
        setSearching(true);
        send("ActivateDeviceDiscovery");
        const limit = setTimeout(() => {
            setSearching(false);
            send("DeactivateDeviceDiscovery");
        }, SEARCH_LIMIT_MS);
        return () => {
            clearTimeout(limit);
            setSearching(false);
            setNotFound(false);
            send("DeactivateDeviceDiscovery");
        };
    }, [enabled, ready, controllerId, run, send]);

    useEffect(() => {
        if (!searching || found) {
            return;
        }
        const timer = setTimeout(() => {
            setNotFound(true);
            setSearching(false);
            if (!searchOnWhenNotFound) {
                send("DeactivateDeviceDiscovery");
            }
        }, NOT_FOUND_AFTER_MS);
        return () => clearTimeout(timer);
    }, [searching, found, searchOnWhenNotFound, send]);

    return {
        devices,
        failures: state.failures,
        searching,
        notFound: notFound && !found,
        hasController: controller !== undefined,
        error,
        restart: useCallback(() => setRun((current) => current + 1), []),
        /** Forgets what was found, e.g. after a device could not be included. */
        reset: useCallback(() => dispatch("reset"), [])
    };
};
