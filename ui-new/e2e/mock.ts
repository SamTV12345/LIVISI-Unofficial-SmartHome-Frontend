import {expect, type APIRequestContext} from "@playwright/test";
import {PORTS} from "../playwright.config";

const control = `http://127.0.0.1:${PORTS.control}/control`;

export type Seen = {method: string; path: string; query: string | null; body: unknown};

/** Steers the mock controller and reads back what the gateway asked it. */
export const mock = (request: APIRequestContext) => ({
    clear: () => request.post(`${control}/clear`),
    requests: async (): Promise<Seen[]> => (await request.get(`${control}/requests`)).json(),
    requestsTo: async (method: string, path: string) => (await mock(request).requests()).filter((r) => r.method === method && r.path === path),
    fail: (method: string, path: string, status: number, body: unknown = {}, times?: number) =>
        request.post(`${control}/fail`, {data: {method, path, status, body, times}}),
    stopFailing: () => request.post(`${control}/stop-failing`),
    event: (event: unknown) => request.post(`${control}/event`, {data: event}),
    dropSockets: () => request.post(`${control}/drop-sockets`),
    violations: async (): Promise<string[]> => (await (await request.get(`${control}/violations`)).json()).violations,
    openSockets: async (): Promise<number> => (await (await request.get(`${control}/violations`)).json()).sockets,
    /** Fails the test when the gateway sent the controller anything that is outside its API reference. */
    expectNoViolations: async () => expect(await mock(request).violations()).toEqual([])
});
