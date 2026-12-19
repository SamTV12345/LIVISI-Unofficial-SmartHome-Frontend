import {beforeEach, describe, expect, it, vi} from "vitest";
import {http, HttpResponse} from "msw";
import {worker} from "@/test/msw/browser";
import {actionRequest, ApiError, openapiFetchClient} from "@/lib/api/openapiClient";
import {clearAuthorizationHeader, setAuthorizationHeader, setSilentRenew} from "@/lib/api/authHeaderStore";

describe("API client", () => {
    beforeEach(() => {
        clearAuthorizationHeader();
        localStorage.clear();
        sessionStorage.clear();
        setSilentRenew(undefined);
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

    it("renews an already-expired token before sending the request, instead of sending the stale one", async () => {
        const renew = vi.fn(() => {
            setAuthorizationHeader("Bearer fresh", Date.now() / 1000 + 3600);
            return Promise.resolve();
        });
        setSilentRenew(renew);
        setAuthorizationHeader("Bearer stale", Date.now() / 1000 - 1);
        let seen: string | null = null;
        worker.use(http.get("/status", ({request}) => {
            seen = request.headers.get("Authorization");
            return HttpResponse.json({});
        }));
        await openapiFetchClient.GET("/status");
        expect(renew).toHaveBeenCalledTimes(1);
        expect(seen).toBe("Bearer fresh");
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

    describe("a failed request", () => {
        const post = (body: unknown = {}) => openapiFetchClient.POST("/action", actionRequest(body));

        it("posts the action as JSON and returns the answer", async () => {
            let received: unknown;
            worker.use(http.post("/action", async ({request}) => {
                received = await request.json();
                return HttpResponse.json({resultCode: "Success"});
            }));
            const body = {type: "SetState", namespace: "core.RWE", target: "/capability/x", id: ""};
            expect((await post(body)).data).toEqual({resultCode: "Success"});
            expect(received).toEqual(body);
        });

        it("throws an ApiError with the status and the body when the gateway refuses", async () => {
            worker.use(http.post("/action", () => HttpResponse.json({errorcode: 3001}, {status: 400})));
            const failure = await post().catch((error: unknown) => error);
            expect(failure).toBeInstanceOf(ApiError);
            expect((failure as ApiError).status).toBe(400);
            expect((failure as ApiError).responseText).toBe(JSON.stringify({errorcode: 3001}));
            expect((failure as ApiError).message).toContain("400");
        });

        it("keeps a plain text error as it is", async () => {
            worker.use(http.post("/action", () => new HttpResponse("bad gateway", {status: 502})));
            const failure = await post().catch((error: unknown) => error);
            expect((failure as ApiError).status).toBe(502);
            expect((failure as ApiError).responseText).toBe("bad gateway");
        });

        it("is an error even when the body is empty", async () => {
            worker.use(http.post("/action", () => new HttpResponse(null, {status: 404})));
            const failure = await post().catch((error: unknown) => error);
            expect(failure).toBeInstanceOf(ApiError);
            expect((failure as ApiError).status).toBe(404);
        });

        it("fails when the network does", async () => {
            worker.use(http.post("/action", () => HttpResponse.error()));
            await expect(post()).rejects.toThrow();
        });
    });
});
