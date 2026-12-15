import createFetchClient from "openapi-fetch";
import createClient from "openapi-react-query";
import type {paths} from "@/lib/api/schema";
import {getAuthorizationHeader} from "@/lib/api/authHeaderStore";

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
    onRequest({request}) {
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

/** `POST /action`; failures arrive as `ApiError`. */
export const useAction = (options?: {onSuccess?: () => unknown}) =>
    apiQueryClient.useMutation("post", "/action", options);
