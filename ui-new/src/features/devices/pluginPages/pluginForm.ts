/**
 * Pages the plugins of the original app program themselves (build 3.44.13). What they show and send is
 * described in the catalog data; the components next to this file draw them.
 */
export type PriceField = {
    param: string,
    /** Tag of the label among the texts. */
    label: string,
    unit: "kwh" | "month",
    /** What the controller calls the value in a tariff it already has. */
    from: string
};

export type TariffSpec = {
    action: string,
    /** Product and version the action goes to; without it, it goes to the capability itself. */
    product?: string,
    namespace?: string,
    /** Type of the capability the tariff belongs to. */
    sensor: string,
    sensorParam?: string,
    dateParam?: string,
    paymentDateParam?: string,
    fields: PriceField[],
    highLow?: {title: string, fields: PriceField[]},
    constants?: Record<string, number | boolean>,
    /** What is stored when the question is answered with no. */
    declined?: Record<string, number | boolean>,
    question?: string,
    yes?: string,
    no?: string,
    other?: string,
    /** Asked for only as long as the controller has no price yet. */
    onlyOnce?: boolean
};

type Texts = {texts: Record<string, string>};

export type TariffForm = Texts & {custom: "tariff", title: string, info: string, tariff: TariffSpec};
export type EncryptionKeyForm = Texts & {custom: "encryptionKey", usage: "Daily" | "Monthly"};
export type GatewayIpForm = Texts & {custom: "gatewayIp", product: string, read: string, write: string, param: string};
export type DeviceLimitForm = Texts & {custom: "deviceLimit", product: string, limit: number};
export type SimpleForm = Texts & {
    custom: "devicePin" | "camera" | "heatingCircuits" | "shutterCalibration" | "sirenTest" | "macAddress" | "lockCode"
        | "lockPin" | "scenarioOffer" | "feedInLimitQuestion" | "feedInLimit" | "heatingPairing"
};
export type PluginForm = TariffForm | EncryptionKeyForm | GatewayIpForm | DeviceLimitForm | SimpleForm;

/** A page that only works in the original app: Netatmo signs in through a page of the controller itself. */
export type ForeignPage = {custom: "NetAtmoInclusionPage"};

/** What a page adds to the device before it is saved. */
export type DevicePatch = {
    config?: Record<string, unknown>,
    volatile?: Record<string, unknown>,
    tags?: Record<string, string>
};

export type PluginPageProps<Form extends PluginForm = SimpleForm> = {
    form: Form,
    /** Id of the device, once there is one. */
    deviceId: string,
    /** The controller refused what was entered here. */
    refused: boolean,
    onChange: (patch: DevicePatch) => void,
    /** Goes on by one page, or by more when the answer makes the next one pointless. */
    onNext: (pages?: number) => void,
    /** Leaves out all remaining pages. */
    onFinish: () => void
};
