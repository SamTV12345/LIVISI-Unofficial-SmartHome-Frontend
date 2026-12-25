import {useState} from "react";
import {useTranslation} from "react-i18next";
import {PrimaryButton} from "@/components/ui/PrimaryButton";
import {FIELD, Input} from "@/components/ui/TextInput";
import {DurationField} from "@/features/automation/DurationField";
import {RuleStateTest, useStateLabel} from "@/features/automation/RuleStateTest";
import type {CapabilityOption} from "@/features/automation/ruleDraftTypes";
import {defaultTest, stateInfoOf} from "@/features/automation/ruleStates";
import {messageProblem, testOf, triggerFor, type Message} from "@/features/notifications/messages";
import {refreshNotifications} from "@/features/notifications/useNotifications";
import {apiQueryClient} from "@/lib/api/openapiClient";
import {cn} from "@/lib/utils";

const LABEL = "flex flex-col gap-1 text-sm text-ink-soft";

type Props = {message: Message, isNew: boolean, sources: CapabilityOption[], onDone: () => void};

export const MessageForm = ({message, isNew, sources, onDone}: Props) => {
    const {t} = useTranslation();
    const nameOf = useStateLabel();
    const [draft, setDraft] = useState(message);
    const [tried, setTried] = useState(false);
    const [confirming, setConfirming] = useState(false);
    const done = async () => {
        await refreshNotifications();
        onDone();
    };
    const save = apiQueryClient.useMutation("put", "/notifications/messages/{id}", {meta: {failed: t("ui_new.notifications.save_failed")}, onSuccess: done});
    const remove = apiQueryClient.useMutation("delete", "/notifications/messages/{id}", {meta: {failed: t("ui_new.notifications.remove_failed")}, onSuccess: done});
    const params = {path: {id: draft.id}};

    const change = (patch: Partial<Message>) => setDraft({...draft, ...patch});
    const source = sources.find((option) => option.id === draft.trigger.capability);
    const info = stateInfoOf(source);
    const problem = messageProblem(draft);
    const pick = (id: string) => {
        const next = stateInfoOf(sources.find((option) => option.id === id));
        if (next) change({trigger: triggerFor(id, next, defaultTest(next))});
    };
    const channel = (key: "push" | "sms") => <label className="flex min-h-11 items-center gap-3 text-ink">
        <input type="checkbox" className="size-5 accent-brand" checked={draft[key]} onChange={(event) => change({[key]: event.target.checked})}/>
        {t(`ui_new.notifications.channel_${key}`)}
    </label>;

    return <form className="space-y-4" onSubmit={(event) => {
        event.preventDefault();
        setTried(true);
        if (!problem) save.mutate({params, body: draft});
    }}>
        <label className={LABEL}>
            {t("ui_new.notifications.message_name")}
            <Input maxLength={64} value={draft.name} onChange={(event) => change({name: event.target.value})}/>
        </label>
        <label className={LABEL}>
            {t("ui_new.notifications.message_text")}
            <textarea className={cn(FIELD, "py-3 text-base")} rows={2} maxLength={300} value={draft.text} onChange={(event) => change({text: event.target.value})}/>
        </label>
        <div>
            <label className={LABEL}>
                {t("ui_new.notifications.message_source")}
                <select className={cn(FIELD, "text-base")} value={source?.id ?? ""} onChange={(event) => pick(event.target.value)}>
                    {!source && <option value="">{t("ui_new.rule_editor.unknown_device")}</option>}
                    {sources.map((option) => <option key={option.id} value={option.id}>{nameOf(option, stateInfoOf(option))}</option>)}
                </select>
            </label>
            {info && <RuleStateTest info={info} mood="when" test={testOf(draft.trigger)} onChange={(test) => change({trigger: triggerFor(draft.trigger.capability, info, test)})}/>}
        </div>
        <fieldset>
            <legend className="text-sm text-ink-soft">{t("ui_new.notifications.channels")}</legend>
            {channel("push")}
            {channel("sms")}
        </fieldset>
        <DurationField label={t("ui_new.notifications.pause")} hint={t("ui_new.notifications.pause_hint")} seconds={draft.pause_seconds} onChange={(pause_seconds) => change({pause_seconds})}/>
        {tried && problem && <p role="alert" className="text-sm text-alarm-text">{t(`ui_new.notifications.problem_${problem}`)}</p>}
        <div className="flex flex-col gap-2 sm:flex-row">
            <PrimaryButton type="submit" filled disabled={save.isPending}>{t("ui_new.common.save")}</PrimaryButton>
            <PrimaryButton status="warning" onClick={onDone}>{t("ui_new.remove_device.cancel")}</PrimaryButton>
            {!isNew && <PrimaryButton status="error" filled={confirming} disabled={remove.isPending}
                                      onClick={() => confirming ? remove.mutate({params}) : setConfirming(true)}>
                {t(confirming ? "ui_new.remove_device.confirm_button" : "ui_new.notifications.message_remove")}
            </PrimaryButton>}
        </div>
    </form>;
};
