import {useEffect} from "react";
import {useClientState} from "@/app/store";
import {SocketClient} from "@/app/realtime/socketClient";
import {SocketMessage} from "@/models/SocketMessage";
import {applyRealtimeMessage} from "@/app/realtime/applyRealtimeMessage";
import {publishSocketMessage} from "@/app/realtime/socketMessages";
import {getAllThings, invalidateAllThings, patchAllThings} from "@/app/allThings";

const REFRESH_DEBOUNCE_MS = 400;

/**
 * Keeps the `/api/all` cache entry current: events from the socket are patched
 * into it, and anything a patch cannot express triggers a (debounced) refetch.
 * The periodic full sync is the query's own `refetchInterval`.
 */
export const useRealtimeSync = () => {
    const setSocketConnected = useClientState((state) => state.setSocketConnected);

    useEffect(() => {
        let refreshTimer: ReturnType<typeof setTimeout> | undefined;
        const queueRefresh = () => {
            if (refreshTimer) {
                clearTimeout(refreshTimer);
            }
            refreshTimer = setTimeout(() => {
                refreshTimer = undefined;
                void invalidateAllThings();
            }, REFRESH_DEBOUNCE_MS);
        };

        const socketClient = new SocketClient<SocketMessage>({
            onConnectionChange: setSocketConnected,
            onMessage: (message) => {
                publishSocketMessage(message);
                const patchResult = applyRealtimeMessage(getAllThings(), message);
                if (patchResult.patched && patchResult.nextAllThings) {
                    const next = patchResult.nextAllThings;
                    patchAllThings(() => next);
                }
                if (patchResult.needsRefresh) {
                    queueRefresh();
                }
            }
        });
        socketClient.connect();

        return () => {
            socketClient.disconnect();
            setSocketConnected(false);
            if (refreshTimer) {
                clearTimeout(refreshTimer);
            }
        };
    }, [setSocketConnected]);
};
