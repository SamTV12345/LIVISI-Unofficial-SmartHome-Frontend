import {Suspense, useState, useTransition} from "react";
import {Link} from "react-router-dom";
import {useTranslation} from "react-i18next";
import {useAllThings} from "@/app/allThings";
import {PageSkeleton} from "@/app/layout/PageSkeleton";
import {Notice} from "@/components/ui/Notice";
import {PageComponent} from "@/components/ui/PageComponent";
import {PrimaryButton} from "@/components/ui/PrimaryButton";
import {Segmented} from "@/components/ui/Segmented";
import {deviceLink} from "@/features/devices/useSelectedDevice";
import {forgetMessages, rememberRead, unreadIds} from "@/features/messages/messageActions";
import {daysAgo, deviceToFix, messagesByDay} from "@/features/messages/messageList";
import {useMessageDescription} from "@/features/messages/useMessageDescription";
import {apiQueryClient} from "@/lib/api/openapiClient";
import {formatAsHourMinute} from "@/lib/timeUtils";
import {cn} from "@/lib/utils";
import type {Message} from "@/models/Messages";

type Filter = "all" | "todo";

const useDayName = () => {
    const {t, i18n} = useTranslation();
    return (day: string): string => {
        const ago = daysAgo(day, new Date());
        if (ago === 0) return t("ui_new.news.today");
        if (ago === 1) return t("ui_new.news.yesterday");
        return new Intl.DateTimeFormat(i18n.language, {weekday: "long", day: "numeric", month: "long", year: ago > 300 ? "numeric" : undefined}).format(new Date(`${day}T12:00:00`));
    };
};

const MessageRow = ({message}: {message: Message}) => {
    const {t} = useTranslation();
    const {devices = {}} = useAllThings();
    const {title, description} = useMessageDescription()(message);
    const broken = deviceToFix(message, devices);
    return <li className="flex flex-wrap items-center gap-x-4 gap-y-2 py-3.5">
        <time dateTime={message.timestamp} className="w-12 self-start pt-0.5 text-ink-soft tabular-nums">{formatAsHourMinute(message.timestamp)}</time>
        <Link to={`/news/${message.id}`} className="group min-w-0 flex-1 basis-52">
            <span className={cn("block group-hover:underline", !message.read && "font-semibold", broken && "text-alarm-text")}>
                {title}{!message.read && <span className="ml-2 inline-block size-2 rounded-full bg-brand align-middle"><span className="sr-only">{t("ui_new.news.unread")}</span></span>}
            </span>
            <span className="line-clamp-2 text-sm text-ink-soft">{description}</span>
        </Link>
        {broken && <Link to={deviceLink(broken.id)} className="ml-16 inline-flex min-h-11 items-center rounded-xl bg-surface-soft px-4 font-semibold text-brand-text sm:ml-0">{t("ui_new.problem.show")}</Link>}
    </li>;
};

/** What can be done with all messages at once. One request per message; only what the controller confirmed is changed here. */
const useMessageActions = (messages: Message[]) => {
    const markRead = apiQueryClient.useMutation("put", "/message/{message_id}");
    const remove = apiQueryClient.useMutation("delete", "/message/{message_id}");
    const [pending, startTransition] = useTransition();
    const [failed, setFailed] = useState(false);

    const forEach = (ids: string[], run: (id: string) => Promise<unknown>, done: (ok: string[]) => void) => startTransition(async () => {
        const results = await Promise.allSettled(ids.map((id) => run(id)));
        const ok = ids.filter((_id, index) => results[index].status === "fulfilled");
        done(ok);
        setFailed(ok.length !== ids.length);
    });

    return {
        pending,
        failed,
        markAllRead: () => forEach(unreadIds(messages), (id) => markRead.mutateAsync({params: {path: {message_id: id}}, body: {read: true}}), rememberRead),
        deleteAll: () => forEach(messages.map((message) => message.id), (id) => remove.mutateAsync({params: {path: {message_id: id}}}), forgetMessages)
    };
};

const NewsPageContent = () => {
    const {t} = useTranslation();
    const {devices = {}} = useAllThings();
    const {data} = apiQueryClient.useSuspenseQuery("get", "/message");
    const messages = (data as Message[] | undefined) ?? [];
    const todo = messages.filter((message) => deviceToFix(message, devices));
    const [filter, setFilter] = useState<Filter>("all");
    const [confirming, setConfirming] = useState(false);
    const {pending, failed, markAllRead, deleteAll} = useMessageActions(messages);
    const dayName = useDayName();
    const days = messagesByDay(filter === "all" ? messages : todo);

    return <PageComponent
        title={t("ui_new.news.page_title")}
        actionButton={<Segmented<Filter>
            label={t("ui_new.news.filter")}
            value={filter}
            onChange={setFilter}
            options={[{value: "all", label: t("ui_new.news.filter_all")}, {value: "todo", label: t("ui_new.news.filter_todo", {count: todo.length})}]}
        />}
    >
        {failed && <Notice tone="alarm">{t("ui_new.news.action_failed")}</Notice>}
        {days.length === 0 && <p className="rounded-2xl bg-surface p-8 text-center text-ink-soft">
            {t(filter === "all" ? "ui_new.news.none" : "ui_new.news.none_todo")}
        </p>}
        {days.map(({day, messages: ofDay}) => <section key={day} aria-labelledby={`day-${day}`}>
            <h2 id={`day-${day}`} className="mb-2.5 text-lg font-semibold tracking-tight">{dayName(day)}</h2>
            <ul className="divide-y rounded-2xl bg-surface px-5 py-1">
                {ofDay.map((message) => <MessageRow key={message.id} message={message}/>)}
            </ul>
        </section>)}
        {messages.length > 0 && <div className="flex flex-wrap items-center gap-2.5">
            {confirming
                ? <>
                    <span className="basis-full font-semibold">{t("ui_new.news.delete_all_confirm")}</span>
                    <PrimaryButton className="w-auto" status="error" filled onClick={() => {setConfirming(false); deleteAll();}}>{t("ui_new.news.delete_all_yes")}</PrimaryButton>
                    <PrimaryButton className="w-auto" onClick={() => setConfirming(false)}>{t("ui_new.news.cancel")}</PrimaryButton>
                </>
                : <>
                    <PrimaryButton className="w-auto" disabled={pending || unreadIds(messages).length === 0} onClick={markAllRead}>{t("ui_new.news.mark_all_read")}</PrimaryButton>
                    <PrimaryButton className="w-auto" status="error" disabled={pending} onClick={() => setConfirming(true)}>{t("ui_new.news.delete_all")}</PrimaryButton>
                </>}
        </div>}
    </PageComponent>;
};

export const NewsPage = () => <Suspense fallback={<PageSkeleton cards={4}/>}><NewsPageContent/></Suspense>;
