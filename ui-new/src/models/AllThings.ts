import {CapabilityData, Device} from "@/models/Device";
import {LocationResponse} from "@/models/Location";
import {Message} from "@/models/Messages";
import {Interaction} from "@/models/Interaction";

export type Status = {
    appVersion: string,
    configVersion: number,
    connected: boolean,
    controllerType: string,
    network:{
        backendAvailable: boolean,
        bluetoothHotspotName: string,
        ethCableAttached: boolean,
        ethIpAddress: string,
        ethMacAddress: string,
        hostname: string,
        hotspotActive: boolean,
        inUseAdapter: string,
        wifiActiveSsid: string,
        wifiIpAddress: string,
        wifiMacAddress: string
        wifiSignalStrength: number
        wpsActive: boolean
    }
    osVersion: string,
    serialNumber: string,
    operationStatus: string,
}


export type AllThingsResponse = {
    devices:{
        [key: string]: Device
    }
    capabilities?: CapabilityData[],
    status: Status,
    user_storage: any[],
    locations: LocationResponse[],
    messages: Message[],
    email: EmailConfig,
    sentry_settings?: SentrySettings,
    interactions?: Interaction[]
}

export type EmailConfig = {
    server_address: string,
    server_port_number: number,
    email_username: string,
    email_password: string,
    recipient_list: string[]
    notifications_device_unreachable: boolean,
    notification_device_low_battery: boolean,
}

export type TelegramProviderConfig = {
    kind: "telegram",
    bot_token: string,
    chat_id: string,
    message_thread_id?: number | null,
}

export type WebhookProviderConfig = {
    kind: "webhook",
    url: string,
    bearer_token: string,
}

export type SentryProviderConfig = TelegramProviderConfig | WebhookProviderConfig;

export type SentrySettings = {
    enabled: boolean,
    monitored_device_ids: string[],
    provider: SentryProviderConfig,
}
