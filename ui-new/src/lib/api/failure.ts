import {ApiError} from "@/lib/api/openapiClient";
import {i18next} from "@/language/i18n";
import {toast} from "@/lib/useToast";

/** How the controller says why it refused something; it is always the same shape, and the gateway hands it on as it is. */
export type ControllerRefusal = {errorcode: number, description: string, messages: string[]};

const bodyOf = (error: ApiError): Record<string, unknown> => {
    try {
        const body: unknown = JSON.parse(error.responseText);
        return typeof body === "object" && body !== null ? body as Record<string, unknown> : {};
    } catch {
        return {};
    }
};

export const refusalOf = (error: unknown): ControllerRefusal | undefined => {
    if (!(error instanceof ApiError)) return undefined;
    const {errorcode, description, messages} = bodyOf(error);
    return typeof errorcode === "number"
        ? {
            errorcode,
            description: typeof description === "string" ? description : "",
            messages: Array.isArray(messages) ? messages.map(String) : []
        }
        : undefined;
};

const textOf = (key: string, values: Record<string, unknown> = {}): string => i18next.t(`ui_new.failure.${key}`, values);

/** Nobody answered: the gateway could not reach the controller. */
const UNREACHABLE = [502, 503, 504];

/** The gateway runs without a controller and cannot do this itself. */
const NOT_IN_STANDALONE = 501;

/** Why something failed, in the language of the page; `undefined` when nobody knows. */
export const reasonOf = (error: unknown): string | undefined => {
    const refusal = refusalOf(error);
    if (refusal) {
        const {errorcode: code, description, messages} = refusal;
        const known = i18next.exists(`ui_new.failure.code_${code}`);
        const reason = known ? textOf(`code_${code}`) : description || textOf("unknown");
        // The messages name what is wrong with this very request, so they are worth reading in any language.
        return [`${reason} (${textOf("code", {code})})`, ...messages].join("\n");
    }
    if (error instanceof ApiError) {
        if (error.status === NOT_IN_STANDALONE) return textOf("standalone");
        if (UNREACHABLE.includes(error.status)) return textOf("unreachable");
        // What the gateway itself refuses it explains in a sentence.
        const {error: said} = bodyOf(error);
        return typeof said === "string" && said ? said : textOf("status", {status: error.status});
    }
    if (error instanceof DOMException) return textOf("timeout");
    // What `fetch` throws when there is no connection.
    if (error instanceof TypeError) return textOf("offline");
    return undefined;
};

/** Shows what did not work and why. */
export const showFailure = (title: string | undefined, error: unknown) => {
    toast({variant: "destructive", duration: 10_000, title: title ?? textOf("title"), description: reasonOf(error)});
};
