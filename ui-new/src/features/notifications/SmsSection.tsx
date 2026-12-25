import {useActionState} from "react";
import {MessageSquareText} from "lucide-react";
import {useTranslation} from "react-i18next";
import {Link} from "@/components/ui/ExternalLink";
import {ModernSection} from "@/components/ui/ModernSurface";
import {PrimaryButton} from "@/components/ui/PrimaryButton";
import {SubmitButton} from "@/components/ui/SubmitButton";
import {Input} from "@/components/ui/TextInput";
import {phoneNumbers} from "@/features/notifications/messages";
import {refreshNotifications, useTestMessage} from "@/features/notifications/useNotifications";
import {apiQueryClient} from "@/lib/api/openapiClient";
import type {components} from "@/lib/api/schema";
import {toast} from "@/lib/useToast";

const LABEL = "flex flex-col gap-1 text-sm text-ink-soft";

export const SmsSection = ({sms}: {sms: components["schemas"]["SmsDoc"]}) => {
    const {t} = useTranslation();
    const save = apiQueryClient.useMutation("put", "/notifications/sms", {meta: {failed: t("ui_new.notifications.sms_failed")}});
    const test = useTestMessage("sms");
    // The state is what was typed when it failed, so that nobody has to type it again.
    const [failed, submit] = useActionState<{sender: string, recipients: string} | undefined, FormData>(async (_previous, form) => {
        const text = (name: string) => String(form.get(name)).trim();
        const typed = {sender: text("sender"), recipients: text("recipients")};
        try {
            await save.mutateAsync({body: {api_key: text("api_key") || null, sender: typed.sender, recipients: phoneNumbers(typed.recipients)}});
        } catch {
            return typed;
        }
        await refreshNotifications();
        toast({title: t("ui_new.notifications.sms_saved")});
        return undefined;
    }, undefined);
    const shown = failed ?? {sender: sms.sender, recipients: sms.recipients.join(", ")};

    return <ModernSection title={t("ui_new.notifications.sms_title")} icon={<MessageSquareText size={16} aria-hidden/>}
                          description={<>{t("ui_new.notifications.sms_text")} <Link href="https://www.seven.io">seven.io</Link></>}>
        <form action={submit} key={JSON.stringify(shown)} className="space-y-4">
            <label className={LABEL}>
                {t("ui_new.notifications.sms_key")}
                <Input name="api_key" type="password" autoComplete="off" required={!sms.has_api_key}
                       placeholder={sms.has_api_key ? t("ui_new.notifications.sms_key_kept") : undefined}/>
            </label>
            <label className={LABEL}>
                {t("ui_new.notifications.sms_recipients")}
                <Input name="recipients" inputMode="tel" required defaultValue={shown.recipients} placeholder="+49151234567"/>
            </label>
            <label className={LABEL}>
                {t("ui_new.notifications.sms_sender")}
                <Input name="sender" maxLength={16} defaultValue={shown.sender}/>
            </label>
            <SubmitButton>{t("ui_new.common.save")}</SubmitButton>
        </form>
        {sms.has_api_key && sms.recipients.length > 0 &&
            <PrimaryButton className="mt-3" disabled={test.isPending} onClick={test.send}>{t("ui_new.notifications.sms_test")}</PrimaryButton>}
    </ModernSection>;
};
