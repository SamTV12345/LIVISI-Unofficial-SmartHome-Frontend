import {apiQueryClient} from "@/lib/api/openapiClient";
import {useAllThings} from "@/app/allThings";

export type NetworkStatus = {
    backendAvailable?: boolean,
    bluetoothHotspotName?: string,
    ethCableAttached?: boolean,
    ethIpAddress?: string,
    ethMacAddress?: string,
    hostname?: string,
    hotspotActive?: boolean,
    inUseAdapter?: string,
    wifiActiveSsid?: string,
    wifiIpAddress?: string,
    wifiMacAddress?: string,
    wifiSignalStrength?: number,
    wpsActive?: boolean
}

type StatusResponse = {
    connected?: boolean,
    network?: NetworkStatus
}

export type ActiveConnection = "lan" | "wlan" | "none";

const hasText = (value: unknown): value is string => {
    return typeof value === "string" && value.trim().length > 0;
};

const normalizeAdapter = (adapter: string | undefined): ActiveConnection | undefined => {
    if (!adapter) return undefined;
    const normalized = adapter.trim().toLowerCase();
    if (normalized === "eth" || normalized === "ethernet" || normalized === "lan") return "lan";
    if (normalized === "wifi" || normalized === "wi-fi" || normalized === "wlan") return "wlan";
    return undefined;
};

export const resolveActiveConnection = (network: NetworkStatus | undefined): ActiveConnection => {
    const byAdapter = normalizeAdapter(network?.inUseAdapter);
    if (byAdapter) return byAdapter;

    const hasLanAddress = hasText(network?.ethIpAddress);
    const hasWifiAddress = hasText(network?.wifiIpAddress);
    const hasWifiSsid = hasText(network?.wifiActiveSsid);

    if (hasLanAddress && !hasWifiAddress) return "lan";
    if (hasWifiAddress || hasWifiSsid) return "wlan";
    if (network?.ethCableAttached) return "lan";
    return "none";
};

export const isWifiProfilePresent = (network: NetworkStatus | undefined): boolean => {
    return hasText(network?.wifiActiveSsid) || hasText(network?.wifiIpAddress);
};

export const useNetworkStatus = (pollMs = 6000) => {
    const allThings = useAllThings();
    // Until the first answer, the status that came with /api/all is shown.
    const fallback: StatusResponse = {
        connected: allThings.status?.connected,
        network: allThings.status?.network as NetworkStatus | undefined
    };
    const status = apiQueryClient.useQuery("get", "/status", undefined, {
        refetchInterval: pollMs,
        staleTime: 0,
        placeholderData: fallback as never,
        select: (response) => response as StatusResponse
    });

    const network = status.data?.network;
    const activeConnection = resolveActiveConnection(network);
    const error = status.isError
        ? "Netzwerkstatus konnte nicht geladen werden."
        : status.data && !status.data.network
            ? "Netzwerkdaten sind aktuell nicht verfügbar."
            : undefined;
    return {
        network,
        controllerConnected: status.data?.connected,
        activeConnection,
        loading: status.isPending || (status.isPlaceholderData && status.isFetching && !fallback.network),
        error,
        refresh: async () => {
            await status.refetch();
        }
    };
};
