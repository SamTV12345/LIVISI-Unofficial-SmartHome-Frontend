import type {Message} from "@/models/Messages";
import type {Device} from "@/models/Device";
import type {MessageReturnType} from "@/features/messages/messageDetermining";

export type MessageTemplate = {
    title: Record<string, string>,
    body: Record<string, string>,
    icon?: string | null
};
export type MessageTemplates = Record<string, MessageTemplate>;

/** What the placeholders of a message text can be filled with. */
export type MessageContext = {
    language: string,
    /** The device a message is about, if it names one. */
    device?: Device,
    /** The type of the controller; the controller's own messages are worded per controller type. */
    controllerType?: string
};

const lastSegment = (value: string) => value.split("/").pop() ?? value;

/**
 * The original app's lookup: a text for the device type wins over the general text of the product,
 * `<product type>-<device type>-<message type>` before `<product type>-<message type>`.
 */
export const findTemplate = (templates: MessageTemplates, message: Message, deviceType?: string): MessageTemplate | undefined => {
    const namespace = message.namespace;
    if (!namespace) {
        return undefined;
    }
    const type = lastSegment(message.type);
    return (deviceType ? templates[`${namespace}-${deviceType}-${type}`] : undefined) ?? templates[`${namespace}-${type}`];
};

const upperFirst = (value: string) => value.charAt(0).toUpperCase() + value.slice(1);

const pad = (value: number) => String(value).padStart(2, "0");

/**
 * The name of the plugin a message is about, e.g. of `properties.productType`, in the plugin's own words.
 * Plugins that give no name are shown by their product type, as the original app does.
 */
const appNameOf = (templates: MessageTemplates, message: Message, language: string): string | undefined => {
    const productType = message.properties?.productType;
    if (typeof productType !== "string" || productType === "") {
        return undefined;
    }
    const names = templates[`${productType}-AppName`]?.title;
    return (names && inLanguage(names, language)) ?? productType;
};

const placeholders = (message: Message, context: MessageContext, appName?: string): Record<string, string> => {
    const values: Record<string, string> = {};
    if (appName) {
        values.AppName = appName;
    }
    const date = new Date(message.timestamp);
    if (!Number.isNaN(date.getTime())) {
        values.MessageDate = date.toLocaleDateString(context.language, {day: "2-digit", month: "2-digit", year: "numeric"});
        values.MessageHour = `${pad(date.getHours())}:${pad(date.getMinutes())}`;
    }
    const device = context.device;
    if (device) {
        values.DeviceName = device.config?.name ?? "";
        values.LocationName = device.locationData?.config?.name ?? "";
        values.SerialNumber = device.serialNumber ?? "";
        values.DeviceType = device.type;
    }
    // Properties of the message fill the placeholder of the same name, `deviceName` the `{DeviceName}`.
    for (const [key, value] of Object.entries(message.properties ?? {})) {
        if ((typeof value === "string" || typeof value === "number") && String(value) !== "") {
            values[upperFirst(key)] = String(value);
        }
    }
    return values;
};

const fill = (text: string, values: Record<string, string>) =>
    text.replace(/\{([A-Za-z0-9_]+)\}/g, (_, name: string) => values[name] ?? "").replace(/ {2,}/g, " ").trim();

const inLanguage = (texts: Record<string, string>, language: string): string | undefined =>
    texts[language] ?? texts.en ?? texts.de;

/** The title and text the controller's plugins give a message, or nothing when no plugin words it. */
export const describeWithTemplates = (templates: MessageTemplates, message: Message, context: MessageContext): MessageReturnType | undefined => {
    const template = findTemplate(templates, message, context.device?.type ?? context.controllerType);
    if (!template) {
        return undefined;
    }
    const title = inLanguage(template.title, context.language);
    const body = inLanguage(template.body, context.language);
    if (title === undefined && body === undefined) {
        return undefined;
    }
    const values = placeholders(message, context, appNameOf(templates, message, context.language));
    return {title: fill(title ?? "", values), description: fill(body ?? "", values)};
};
