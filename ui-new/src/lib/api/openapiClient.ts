import createFetchClient from "openapi-fetch";
import createClient from "openapi-react-query";
import type {paths} from "@/lib/api/schema";
import {ensureFreshToken, getAuthorizationHeader} from "@/lib/api/authHeaderStore";

export class ApiError extends Error {
    constructor(readonly status: number, readonly responseText: string) {
        super(`HTTP request failed with status ${status}`);
    }
}

export const openapiFetchClient = createFetchClient<paths>({
    baseUrl: "",
    credentials: "same-origin"
});

openapiFetchClient.use({
    async onRequest({request}) {
        // The 60-second timer in OIDCRefresher renews the token ahead of time, but a request
        // can still find it already stale (the renew is still in flight, or the timer simply
        // has not ticked yet); wait for a fresh one rather than send one the gateway will
        // reject as expired.
        await ensureFreshToken();
        const authorization = getAuthorizationHeader();
        if (authorization && !request.headers.has("Authorization")) {
            request.headers.set("Authorization", authorization);
        }
        return request;
    },
    // openapi-fetch hands HTTP errors back as a value; react-query wants them thrown,
    // and an empty error body would otherwise look like success.
    async onResponse({response}) {
        if (!response.ok) {
            throw new ApiError(response.status, await response.clone().text());
        }
        return response;
    }
});

export const apiQueryClient = createClient(openapiFetchClient);

/** The gateway forwards commands to the controller, which may take a while. */
const ACTION_TIMEOUT_MS = 15_000;

/** Request for `useAction().mutate(...)`: the command body with the usual timeout. */
export const actionRequest = (body: unknown) => ({
    body,
    signal: AbortSignal.timeout(ACTION_TIMEOUT_MS)
});

/** `POST /action`; failures arrive as `ApiError`. `failed` is the title of the toast that reports them. */
export const useAction = ({failed, ...options}: {onSuccess?: () => unknown, failed?: string | false} = {}) =>
    apiQueryClient.useMutation("post", "/action", {...options, meta: {failed}});
