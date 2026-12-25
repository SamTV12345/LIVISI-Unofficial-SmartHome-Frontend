import {useTranslation} from "react-i18next";
import {queryClient} from "@/app/queryClient";
import {apiQueryClient} from "@/lib/api/openapiClient";
import {toast} from "@/lib/useToast";

export const useNotifications = () => apiQueryClient.useSuspenseQuery("get", "/notifications").data;

export const refreshNotifications = () =>
    queryClient.invalidateQueries({queryKey: apiQueryClient.queryOptions("get", "/notifications").queryKey});

/** Sends a message right away to everybody who gets them this way. */
export const useTestMessage = (channel: "push" | "sms") => {
    const {t} = useTranslation();
    const {mutate, isPending} = apiQueryClient.useMutation("post", "/notifications/test", {
        meta: {failed: t("ui_new.notifications.test_failed")},
        onSuccess: () => {
            toast({title: t("ui_new.notifications.test_sent")});
        },
        // A device that is gone was removed on the way.
        onSettled: () => refreshNotifications()
    });
    const body = {title: "LIVISI", text: t("ui_new.notifications.test_text"), push: channel === "push", sms: channel === "sms"};
    return {isPending, send: () => mutate({body})};
};
