import {describe, expect, it} from "vitest";
import {ApiError} from "@/lib/api/openapiClient";
import {classifyRouteError} from "@/app/routeError";

describe("classifyRouteError", () => {
    it.each([502, 503, 504])("a gateway answering %i means the central is unavailable", (status) => {
        expect(classifyRouteError(new ApiError(status, ""))).toBe("central_unavailable")
    })

    it("a browser that cannot reach the gateway means the central is unavailable", () => {
        expect(classifyRouteError(new TypeError("Failed to fetch"))).toBe("central_unavailable")
    })

    it("other API errors and plain bugs stay unexpected", () => {
        expect(classifyRouteError(new ApiError(500, ""))).toBe("unexpected")
        expect(classifyRouteError(new ApiError(404, ""))).toBe("unexpected")
        expect(classifyRouteError(new TypeError("x is undefined"))).toBe("unexpected")
        expect(classifyRouteError(undefined)).toBe("unexpected")
    })
})
