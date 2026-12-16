import {useCallback} from "react";
import {useTranslation} from "react-i18next";
import {apiQueryClient} from "@/lib/api/openapiClient";
import {getAllThings} from "@/app/allThings";
import type {Message} from "@/models/Messages";
import type {Device} from "@/models/Device";
import {determineTitleAndDescription, type MessageReturnType} from "@/features/messages/messageDetermining";
import {describeWithTemplates, type MessageTemplates} from "@/features/messages/messageTemplates";

const deviceOf = (message: Message): Device | undefined => {
    const devices = getAllThings()?.devices ?? {};
    const named = message.devices?.[0]?.split("/").pop();
    if (named && devices[named]) {
        return devices[named];
    }
    const capability = message.capabilities?.[0]?.split("/").pop();
    return capability
        ? Object.values(devices).find((device) => device.capabilities?.some((entry) => entry.split("/").pop() === capability))
        : undefined;
};

const controllerOf = (): Device | undefined =>
    Object.values(getAllThings()?.devices ?? {}).find((device) => device.type === "SHCA" || device.type === "SHC");

/**
 * The wording of a message like the original app finds it: from the plugins of the controller.
 * What no plugin words falls back to the texts built into this UI.
 */
export const useMessageDescription = (): (message: Message) => MessageReturnType => {
    const {i18n} = useTranslation();
    const {data} = apiQueryClient.useQuery("get", "/message-templates", undefined, {
        staleTime: 60 * 60_000,
        retry: false
    });
    const templates = (data as {templates?: MessageTemplates} | undefined)?.templates;
    const language = i18n.language.split("-")[0];

    return useCallback((message: Message) => {
        if (templates) {
            const device = deviceOf(message);
            const described = describeWithTemplates(templates, message, {
                language,
                device,
                controllerType: device ? undefined : controllerOf()?.type
            });
            if (described) {
                return described;
            }
        }
        return determineTitleAndDescription(message);
    }, [templates, language]);
};
