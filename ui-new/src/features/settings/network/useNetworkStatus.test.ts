import {describe, expect, it} from "vitest";
import {isWifiProfilePresent, resolveActiveConnection} from "@/features/settings/network/useNetworkStatus";

describe("resolveActiveConnection", () => {
    it("trusts the adapter the controller reports", () => {
        expect(resolveActiveConnection({inUseAdapter: "eth"})).toBe("lan");
        expect(resolveActiveConnection({inUseAdapter: " Ethernet "})).toBe("lan");
        expect(resolveActiveConnection({inUseAdapter: "LAN"})).toBe("lan");
        expect(resolveActiveConnection({inUseAdapter: "wifi"})).toBe("wlan");
        expect(resolveActiveConnection({inUseAdapter: "Wi-Fi"})).toBe("wlan");
        expect(resolveActiveConnection({inUseAdapter: "wlan"})).toBe("wlan");
    });

    it("derives it from the addresses when the adapter is unknown", () => {
        expect(resolveActiveConnection({ethIpAddress: "192.168.1.2"})).toBe("lan");
        expect(resolveActiveConnection({ethIpAddress: "192.168.1.2", wifiIpAddress: "192.168.1.3"})).toBe("wlan");
        expect(resolveActiveConnection({wifiActiveSsid: "Home"})).toBe("wlan");
        expect(resolveActiveConnection({inUseAdapter: "usb", wifiIpAddress: "10.0.0.2"})).toBe("wlan");
    });

    it("falls back to the cable and then to none", () => {
        expect(resolveActiveConnection({ethCableAttached: true})).toBe("lan");
        expect(resolveActiveConnection({ethCableAttached: false})).toBe("none");
        expect(resolveActiveConnection({})).toBe("none");
        expect(resolveActiveConnection(undefined)).toBe("none");
    });

    it("treats blank texts as missing", () => {
        expect(resolveActiveConnection({ethIpAddress: "   ", wifiActiveSsid: ""})).toBe("none");
    });

    it("matches the real controller's status", () => {
        expect(resolveActiveConnection({
            inUseAdapter: "eth", ethCableAttached: true, ethIpAddress: "192.168.1.183", wifiActiveSsid: "", wifiIpAddress: ""
        })).toBe("lan");
    });
});

describe("isWifiProfilePresent", () => {
    it("needs an SSID or an address", () => {
        expect(isWifiProfilePresent({wifiActiveSsid: "Home"})).toBe(true);
        expect(isWifiProfilePresent({wifiIpAddress: "10.0.0.2"})).toBe(true);
        expect(isWifiProfilePresent({wifiActiveSsid: " ", wifiIpAddress: ""})).toBe(false);
        expect(isWifiProfilePresent(undefined)).toBe(false);
    });
});
