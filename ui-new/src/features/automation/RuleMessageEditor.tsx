import {useTranslation} from "react-i18next";
import {Link} from "react-router-dom";
import {FIELD} from "@/components/ui/TextInput";
import {newRuleMessage} from "@/features/automation/ruleMessages";
import type {RuleMessage} from "@/features/automation/ruleDraftTypes";
import {apiQueryClient} from "@/lib/api/openapiClient";
import {cn} from "@/lib/utils";

type Props = {message: RuleMessage | undefined, /** The rule does nothing else, so the message cannot be taken away. */ only: boolean, onChange: (message: RuleMessage | undefined) => void};

/** Who would get a message; until the answer is there nobody is said to be missing. */
export const useReceivers = () => {
    const {data} = apiQueryClient.useQuery("get", "/notifications");
    return {push: !data || data.push.devices.length > 0, sms: !data || (data.sms.has_api_key && data.sms.recipients.length > 0)};
};

/** "Send a message" next to whatever else a rule does. */
export const RuleMessageEditor = ({message, only, onChange}: Props) => {
    const {t} = useTranslation();
    const receivers = useReceivers();
    const missing = message && (["push", "sms"] as const).find((channel) => message[channel] && !receivers[channel]);
    return <div className="mt-4 rounded-xl border p-4">
        {!only && <label className="flex min-h-11 items-center gap-3 font-semibold text-ink">
            <input type="checkbox" className="size-5 accent-brand" checked={message !== undefined}
                   onChange={(event) => onChange(event.target.checked ? newRuleMessage(receivers.push || !receivers.sms ? undefined : {push: false, sms: true}) : undefined)}/>
            {t("ui_new.rule_editor.message_also")}
        </label>}
        {message && <>
            <label className="mt-2 flex flex-col gap-1 text-sm text-ink-soft">
                {t("ui_new.rule_editor.message_text")}
                <textarea className={cn(FIELD, "py-3 text-base")} rows={2} maxLength={300} value={message.text} onChange={(event) => onChange({...message, text: event.target.value})}/>
            </label>
            <div className="mt-2 flex flex-wrap gap-x-6">
                {(["push", "sms"] as const).map((channel) => <label key={channel} className="flex min-h-11 items-center gap-3 text-ink">
                    <input type="checkbox" className="size-5 accent-brand" checked={message[channel]} onChange={(event) => onChange({...message, [channel]: event.target.checked})}/>
                    {t(`ui_new.notifications.channel_${channel}`)}
                </label>)}
            </div>
            {missing && <p className="mt-1 text-sm text-warn-ink">
                {t(`ui_new.rule_editor.message_no_${missing}`)} <Link className="font-semibold underline" to="/settings/notifications">{t("ui_new.notifications.title")}</Link>
            </p>}
        </>}
    </div>;
};
