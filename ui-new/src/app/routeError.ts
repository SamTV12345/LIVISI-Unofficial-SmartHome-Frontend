import {ApiError} from "@/lib/api/openapiClient";

export type RouteErrorKind = "central_unavailable" | "unexpected"

/** Gateway status codes that say "the controller behind me does not answer". */
const UNAVAILABLE_STATUS = [502, 503, 504]

/**
 * Sorts an error thrown while loading or rendering a route. A gateway that
 * cannot reach the controller, or a browser that cannot reach the gateway
 * (`fetch` rejects with a `TypeError`), is an outage the user can wait out,
 * not a bug in the page.
 */
export const classifyRouteError = (error: unknown): RouteErrorKind => {
    if (error instanceof ApiError && UNAVAILABLE_STATUS.includes(error.status)) {
        return "central_unavailable"
    }
    if (error instanceof TypeError && /fetch|network/i.test(error.message)) {
        return "central_unavailable"
    }
    return "unexpected"
}
