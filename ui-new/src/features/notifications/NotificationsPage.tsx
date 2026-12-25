import {Suspense, useState} from "react";
import {BellRing, Pencil, Plus, Workflow} from "lucide-react";
import {useTranslation} from "react-i18next";
import {Link} from "react-router-dom";
import {useAllThings} from "@/app/allThings";
import {PageSkeleton} from "@/app/layout/PageSkeleton";
import {ModernSection} from "@/components/ui/ModernSurface";
import {PageComponent} from "@/components/ui/PageComponent";
import {PrimaryButton} from "@/components/ui/PrimaryButton";
import {Switch} from "@/components/ui/Switch";
import {buildCapabilityCatalog} from "@/features/automation/capabilityCatalog";
import {MessageForm} from "@/features/notifications/MessageForm";
import {messageSources, newMessage, type Message} from "@/features/notifications/messages";
import {PushSection} from "@/features/notifications/PushSection";
import {SmsSection} from "@/features/notifications/SmsSection";
import {refreshNotifications, useNotifications} from "@/features/notifications/useNotifications";
import {apiQueryClient} from "@/lib/api/openapiClient";

const MessageRow = ({message, onEdit}: {message: Message, onEdit: () => void}) => {
    const {t} = useTranslation();
    const save = apiQueryClient.useMutation("put", "/notifications/messages/{id}", {
        meta: {failed: t("ui_new.notifications.save_failed")}, onSuccess: refreshNotifications
    });
    return <div className="flex min-h-17 items-center gap-2 py-2">
        <span className="min-w-0 flex-1">
            <span className="block font-semibold wrap-break-word">{message.name}</span>
            <span className="block text-sm wrap-break-word text-ink-soft">{message.text}</span>
        </span>
        {message.scenario ? <Link to={`/automation/${message.scenario}`} aria-label={t("ui_new.notifications.open_scenario", {name: message.name})}
                                  className="grid size-11 shrink-0 place-items-center rounded-xl text-ink-soft hover:bg-surface-soft">
            <Workflow size={18}/>
        </Link> : <button type="button" aria-label={t("ui_new.user_states.edit", {name: message.name})} onClick={onEdit}
                className="grid size-11 shrink-0 place-items-center rounded-xl text-ink-soft hover:bg-surface-soft">
            <Pencil size={18}/>
        </button>}
        <Switch label={message.name} checked={message.enabled} disabled={save.isPending}
                onChange={(enabled) => save.mutate({params: {path: {id: message.id}}, body: {...message, enabled}})}/>
    </div>;
};

const Content = () => {
    const {t} = useTranslation();
    const {messages, push, sms} = useNotifications();
    const sources = messageSources(buildCapabilityCatalog(useAllThings()).stateSources);
    const [edited, setEdited] = useState<Message>();
    const close = () => setEdited(undefined);
    const isNew = edited !== undefined && messages.every((message) => message.id !== edited.id);
    const form = edited && <MessageForm key={edited.id} message={edited} isNew={isNew} sources={sources} onDone={close}/>;
    const canSms = sms.has_api_key && sms.recipients.length > 0;
    const add = () => setEdited(sources[0] && newMessage(sources[0], {push: push.devices.length > 0 || !canSms, sms: push.devices.length === 0 && canSms}));

    return <PageComponent title={t("ui_new.notifications.title")} to="/settings">
        <ModernSection title={t("ui_new.notifications.messages")} description={t("ui_new.notifications.messages_text")} icon={<BellRing size={16} aria-hidden/>}>
            <ul className="divide-y">
                {messages.map((message) => <li key={message.id}>
                    {message.id === edited?.id ? <div className="py-4">{form}</div> : <MessageRow message={message} onEdit={() => setEdited(message)}/>}
                </li>)}
            </ul>
            {isNew ? <div className="pt-4">{form}</div> : <PrimaryButton className="mt-3" disabled={sources.length === 0} onClick={add}>
                <Plus size={18} aria-hidden/>{t("ui_new.notifications.message_add")}
            </PrimaryButton>}
        </ModernSection>
        <PushSection push={push}/>
        <SmsSection sms={sms}/>
    </PageComponent>;
};

export const NotificationsPage = () => <Suspense fallback={<PageSkeleton cards={3}/>}><Content/></Suspense>;
