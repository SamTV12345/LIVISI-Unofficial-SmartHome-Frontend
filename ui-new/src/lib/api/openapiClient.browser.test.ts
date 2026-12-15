import {beforeEach, describe, expect, it} from "vitest";
import {http, HttpResponse} from "msw";
import {worker} from "@/test/msw/browser";
import {ApiError, openapiFetchClient, postAction} from "@/lib/api/openapiClient";
import {clearAuthorizationHeader, setAuthorizationHeader} from "@/lib/api/authHeaderStore";

describe("API client", () => {
    beforeEach(() => {
        clearAuthorizationHeader();
        localStorage.clear();
        sessionStorage.clear();
    });

    it("sends the stored authorization with every request", async () => {
        setAuthorizationHeader("Basic abc");
        let seen: string | null = null;
        worker.use(http.get("/status", ({request}) => {
            seen = request.headers.get("Authorization");
            return HttpResponse.json({connected: true});
        }));
        const {data} = await openapiFetchClient.GET("/status");
        expect(seen).toBe("Basic abc");
        expect(data).toMatchObject({connected: true});
    });

    it("builds a basic authorization from the stored login", async () => {
        localStorage.setItem("auth", "c2FtOmdlaGVpbQ==");
        let seen: string | null = null;
        worker.use(http.get("/status", ({request}) => {
            seen = request.headers.get("Authorization");
            return HttpResponse.json({});
        }));
        await openapiFetchClient.GET("/status");
        expect(seen).toBe("Basic c2FtOmdlaGVpbQ==");
    });

    it("sends no authorization when there is none", async () => {
        let seen: string | null = "unset";
        worker.use(http.get("/status", ({request}) => {
            seen = request.headers.get("Authorization");
            return HttpResponse.json({});
        }));
        await openapiFetchClient.GET("/status");
        expect(seen).toBeNull();
    });

    it("does not overwrite an authorization the caller set", async () => {
        setAuthorizationHeader("Basic abc");
        let seen: string | null = null;
        worker.use(http.get("/status", ({request}) => {
            seen = request.headers.get("Authorization");
            return HttpResponse.json({});
        }));
        await openapiFetchClient.GET("/status", {headers: {Authorization: "Bearer mine"}});
        expect(seen).toBe("Bearer mine");
    });

    describe("postAction", () => {
        it("posts the action as JSON and returns the answer", async () => {
            let received: unknown;
            worker.use(http.post("/action", async ({request}) => {
                received = await request.json();
                return HttpResponse.json({resultCode: "Success"});
            }));
            const body = {type: "SetState", namespace: "core.RWE", target: "/capability/x", id: ""};
            expect(await postAction(body)).toEqual({resultCode: "Success"});
            expect(received).toEqual(body);
        });

        it("throws an ApiError with the status and the body when the gateway refuses", async () => {
            worker.use(http.post("/action", () => HttpResponse.json({errorcode: 3001}, {status: 400})));
            const failure = await postAction({}).catch((error: unknown) => error);
            expect(failure).toBeInstanceOf(ApiError);
            expect((failure as ApiError).status).toBe(400);
            expect((failure as ApiError).responseText).toBe(JSON.stringify({errorcode: 3001}));
            expect((failure as ApiError).message).toContain("400");
        });

        it("keeps a plain text error as it is", async () => {
            worker.use(http.post("/action", () => new HttpResponse("bad gateway", {status: 502})));
            const failure = await postAction({}).catch((error: unknown) => error);
            expect((failure as ApiError).status).toBe(502);
            expect((failure as ApiError).responseText).toBe("bad gateway");
        });

        it("fails when the network does", async () => {
            worker.use(http.post("/action", () => HttpResponse.error()));
            await expect(postAction({})).rejects.toThrow();
        });
    });
});
