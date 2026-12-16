// Entfernt aus einem HAR alles, was nicht für die Form der API nötig ist und was Geheimnisse
// oder persönliche Daten enthalten kann. Läuft lokal, bevor das HAR irgendwohin geschickt wird.

const SECRET_HEADERS = /^(authorization|cookie|set-cookie|proxy-authorization|x-.*(token|key|auth).*)$/i;
const EXACT_KEYS = new Set(["pin", "puc", "key", "lat", "lng", "lon", "zip", "mac", "psk"]);
const KEY_PARTS = ["password", "passwd", "token", "secret", "apikey", "serial", "macaddress", "latitude", "longitude", "postal", "email", "ssid", "accountname", "username"];
const STATIC_MIME = /^(image|font|audio|video)\/|text\/css|javascript|text\/html|wasm/i;
const REDACTED = "<geschwärzt>";

export const isSecretKey = (name) => {
    const key = String(name).toLowerCase();
    return EXACT_KEYS.has(key) || KEY_PARTS.some((part) => key.includes(part));
};

const redactValue = (value) => {
    if (Array.isArray(value)) return value.map(redactValue);
    if (value && typeof value === "object") {
        return Object.fromEntries(Object.entries(value).map(([key, inner]) => [key, isSecretKey(key) ? REDACTED : redactValue(inner)]));
    }
    return value;
};

/** JSON-Text mit geschwärzten Feldern; Text, der kein JSON ist, wird verworfen statt durchgereicht. */
export const redactJsonText = (text) => {
    if (text === undefined || text === null || text === "") return text;
    try {
        return JSON.stringify(redactValue(JSON.parse(text)));
    } catch {
        return REDACTED;
    }
};

const redactUrl = (url) => {
    try {
        const parsed = new URL(url);
        for (const name of [...parsed.searchParams.keys()]) {
            if (isSecretKey(name)) parsed.searchParams.set(name, REDACTED);
        }
        return parsed.toString();
    } catch {
        return url;
    }
};

const cleanHeaders = (headers = []) => headers.filter((header) => !SECRET_HEADERS.test(header.name));

const cleanEntry = (entry) => {
    const {request, response} = entry;
    const cleaned = {
        startedDateTime: entry.startedDateTime,
        time: entry.time,
        request: {
            method: request.method,
            url: redactUrl(request.url),
            httpVersion: request.httpVersion,
            headers: cleanHeaders(request.headers),
            queryString: [],
            cookies: [],
            headersSize: -1,
            bodySize: request.bodySize ?? -1
        },
        response: {
            status: response.status,
            statusText: response.statusText,
            httpVersion: response.httpVersion,
            headers: cleanHeaders(response.headers),
            cookies: [],
            content: {size: response.content?.size ?? 0, mimeType: response.content?.mimeType ?? ""},
            redirectURL: "",
            headersSize: -1,
            bodySize: response.bodySize ?? -1
        },
        cache: {},
        timings: entry.timings
    };
    if (request.postData?.text !== undefined) {
        cleaned.request.postData = {mimeType: request.postData.mimeType, text: redactJsonText(request.postData.text)};
    }
    if (response.content?.text !== undefined) {
        const decoded = response.content.encoding === "base64" ? Buffer.from(response.content.text, "base64").toString("utf8") : response.content.text;
        cleaned.response.content.text = redactJsonText(decoded);
    }
    return cleaned;
};

const isApiCall = (entry) => !STATIC_MIME.test(entry.response?.content?.mimeType ?? "");

/** Behält nur API-Aufrufe, ohne Anmelde-Antworten, mit geschwärzten Geheimnissen. */
export const sanitizeHar = (har) => ({
    log: {
        version: har.log.version,
        creator: har.log.creator,
        entries: har.log.entries
            .filter(isApiCall)
            .filter((entry) => !/\/auth\/|\/login/i.test(new URL(entry.request.url).pathname))
            .map(cleanEntry)
    }
});
