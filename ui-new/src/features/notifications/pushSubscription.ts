/** Without a secure connection a browser has none of this, and an iPhone only has it in the installed app. */
export const isPushSupported = (): boolean =>
    "serviceWorker" in navigator && "PushManager" in window && "Notification" in window;

const WORKER = "/ui/push-worker.js";
const SCOPE = "/ui/";

const hex = (bytes: ArrayBuffer) => Array.from(new Uint8Array(bytes), (byte) => byte.toString(16).padStart(2, "0")).join("");

/** The id under which the gateway lists a subscription. */
export const deviceIdOf = async (endpoint: string): Promise<string> =>
    hex(await crypto.subtle.digest("SHA-256", new TextEncoder().encode(endpoint))).slice(0, 32);

const fromBase64Url = (text: string): Uint8Array<ArrayBuffer> =>
    Uint8Array.from(atob(text.replaceAll("-", "+").replaceAll("_", "/")), (char) => char.charCodeAt(0));

const sameKey = (a: ArrayBuffer | null | undefined, b: Uint8Array): boolean =>
    a !== null && a !== undefined && a.byteLength === b.byteLength && new Uint8Array(a).every((byte, index) => byte === b[index]);

/** The subscription of this browser, if there is one. */
export const currentSubscription = async (): Promise<PushSubscription | null> => {
    if (!isPushSupported()) return null;
    const registration = await navigator.serviceWorker.getRegistration(SCOPE);
    return await registration?.pushManager?.getSubscription() ?? null;
};

export class PushDenied extends Error {}

/** Asks for the permission and subscribes this browser to the messages of the gateway with this key. */
export const subscribe = async (publicKey: string): Promise<PushSubscription> => {
    if (await Notification.requestPermission() !== "granted") throw new PushDenied();
    await navigator.serviceWorker.register(WORKER, {scope: SCOPE});
    const {pushManager} = await navigator.serviceWorker.ready;
    const key = fromBase64Url(publicKey);
    const known = await pushManager.getSubscription();
    if (known && sameKey(known.options.applicationServerKey, key)) return known;
    // It belongs to a gateway that was set up anew.
    await known?.unsubscribe();
    return pushManager.subscribe({userVisibleOnly: true, applicationServerKey: key});
};

const BROWSERS: [RegExp, string][] = [[/Edg/, "Edge"], [/OPR/, "Opera"], [/SamsungBrowser/, "Samsung Internet"], [/Firefox|FxiOS/, "Firefox"], [/Chrome|CriOS/, "Chrome"], [/Safari/, "Safari"]];
const SYSTEMS: [RegExp, string][] = [[/iPhone/, "iPhone"], [/iPad/, "iPad"], [/Android/, "Android"], [/Windows/, "Windows"], [/Mac OS/, "Mac"], [/Linux/, "Linux"]];

/** What the list calls this browser, like "Chrome · Android". */
export const deviceNameOf = (userAgent: string): string =>
    [BROWSERS, SYSTEMS].flatMap((names) => names.find(([pattern]) => pattern.test(userAgent))?.[1] ?? []).join(" · ") || "Browser";

export const registrationOf = (subscription: PushSubscription, name: string) => {
    const {endpoint, keys} = subscription.toJSON();
    return {name, endpoint: endpoint ?? "", p256dh: keys?.p256dh ?? "", auth: keys?.auth ?? ""};
};
