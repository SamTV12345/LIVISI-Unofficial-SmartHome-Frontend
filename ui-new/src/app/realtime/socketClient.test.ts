import {afterEach, beforeEach, describe, expect, it, vi} from "vitest";
import {SocketClient} from "@/app/realtime/socketClient";
import {clearAuthorizationHeader, setAuthorizationHeader} from "@/lib/api/authHeaderStore";

class FakeSocket {
    static OPEN = 1;
    static instances: FakeSocket[] = [];
    readyState = 0;
    onopen: (() => void) | null = null;
    onclose: (() => void) | null = null;
    onerror: (() => void) | null = null;
    onmessage: ((event: {data: string}) => void) | null = null;
    closed = false;
    constructor(readonly url: string) {
        FakeSocket.instances.push(this);
    }
    close() {
        this.closed = true;
        this.readyState = 3;
    }
    open() {
        this.readyState = FakeSocket.OPEN;
        this.onopen?.();
    }
    drop() {
        this.readyState = 3;
        this.onclose?.();
    }
    receive(data: string) {
        this.onmessage?.({data});
    }
}

const setup = () => {
    const onMessage = vi.fn();
    const onConnectionChange = vi.fn();
    const client = new SocketClient<unknown>({onMessage, onConnectionChange});
    return {client, onMessage, onConnectionChange};
};

describe("SocketClient", () => {
    beforeEach(() => {
        FakeSocket.instances = [];
        vi.useFakeTimers();
        vi.stubGlobal("WebSocket", FakeSocket);
        vi.stubGlobal("window", {location: {protocol: "http:", host: "gateway:8000", origin: "http://gateway:8000"}});
        vi.stubGlobal("localStorage", {getItem: () => null});
        vi.stubGlobal("sessionStorage", {getItem: () => null});
        clearAuthorizationHeader();
        vi.spyOn(console, "error").mockImplementation(() => undefined);
    });
    afterEach(() => {
        vi.useRealTimers();
        vi.unstubAllGlobals();
        vi.restoreAllMocks();
    });

    it("connects to the gateway the page came from", () => {
        const {client} = setup();
        client.connect();
        expect(FakeSocket.instances.map((s) => s.url)).toEqual(["ws://gateway:8000/websocket"]);
    });

    it("uses wss on https pages", () => {
        vi.stubGlobal("window", {location: {protocol: "https:", host: "gateway", origin: "https://gateway"}});
        const {client} = setup();
        client.connect();
        expect(FakeSocket.instances[0].url).toBe("wss://gateway/websocket");
    });

    it("passes the authorization as a query parameter", () => {
        setAuthorizationHeader("Basic c2FtOmdlaGVpbQ==");
        const {client} = setup();
        client.connect();
        const url = new URL(FakeSocket.instances[0].url);
        expect(url.searchParams.get("authorization")).toBe("Basic c2FtOmdlaGVpbQ==");
    });

    it("reports the connection state", () => {
        const {client, onConnectionChange} = setup();
        client.connect();
        FakeSocket.instances[0].open();
        expect(onConnectionChange).toHaveBeenLastCalledWith(true);
        FakeSocket.instances[0].onerror?.();
        expect(onConnectionChange).toHaveBeenLastCalledWith(false);
    });

    it("hands over the message inside the envelope", () => {
        const {client, onMessage} = setup();
        client.connect();
        FakeSocket.instances[0].receive(JSON.stringify({message: {source: "/device/x"}}));
        expect(onMessage).toHaveBeenCalledWith({source: "/device/x"});
    });

    it("ignores payloads it cannot parse", () => {
        const {client, onMessage} = setup();
        client.connect();
        FakeSocket.instances[0].receive("not json");
        expect(onMessage).not.toHaveBeenCalled();
        expect(console.error).toHaveBeenCalled();
    });

    it("reconnects with a growing delay and starts over after a success", () => {
        const {client} = setup();
        client.connect();
        FakeSocket.instances[0].drop();
        vi.advanceTimersByTime(999);
        expect(FakeSocket.instances).toHaveLength(1);
        vi.advanceTimersByTime(1);
        expect(FakeSocket.instances).toHaveLength(2);

        FakeSocket.instances[1].drop();
        vi.advanceTimersByTime(1999);
        expect(FakeSocket.instances).toHaveLength(2);
        vi.advanceTimersByTime(1);
        expect(FakeSocket.instances).toHaveLength(3);

        FakeSocket.instances[2].open();
        FakeSocket.instances[2].drop();
        vi.advanceTimersByTime(1000);
        expect(FakeSocket.instances).toHaveLength(4);
    });

    it("never waits longer than thirty seconds", () => {
        const {client} = setup();
        client.connect();
        for (let attempt = 0; attempt < 10; attempt++) {
            FakeSocket.instances[FakeSocket.instances.length - 1].drop();
            vi.advanceTimersByTime(30_000);
        }
        const before = FakeSocket.instances.length;
        FakeSocket.instances[before - 1].drop();
        vi.advanceTimersByTime(29_999);
        expect(FakeSocket.instances).toHaveLength(before);
        vi.advanceTimersByTime(1);
        expect(FakeSocket.instances).toHaveLength(before + 1);
    });

    it("stays closed after disconnect", () => {
        const {client, onConnectionChange} = setup();
        client.connect();
        const socket = FakeSocket.instances[0];
        socket.open();
        client.disconnect();
        expect(socket.closed).toBe(true);
        expect(onConnectionChange).toHaveBeenLastCalledWith(false);
        socket.drop();
        vi.advanceTimersByTime(60_000);
        expect(FakeSocket.instances).toHaveLength(1);
    });

    it("cancels a pending reconnect on disconnect", () => {
        const {client} = setup();
        client.connect();
        FakeSocket.instances[0].drop();
        client.disconnect();
        vi.advanceTimersByTime(60_000);
        expect(FakeSocket.instances).toHaveLength(1);
    });

    it("does not open a second socket while one is open", () => {
        const {client} = setup();
        client.connect();
        FakeSocket.instances[0].open();
        client.connect();
        expect(FakeSocket.instances).toHaveLength(1);
    });
});
