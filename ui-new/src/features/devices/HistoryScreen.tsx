import {useParams, useSearchParams} from "react-router-dom";
import {useTranslation} from "react-i18next";
import {X} from "lucide-react";
import {PageComponent} from "@/components/ui/PageComponent";
import {FIELD} from "@/components/ui/TextInput";
import {useAllThings} from "@/app/allThings";
import {CapabilityHistory} from "@/features/devices/CapabilityHistory";
import {groupByRoom, isShown} from "@/features/devices/deviceModel";
import {fits, idOf, measurementsOf, type Measurement} from "@/features/devices/measurements";
import {cn} from "@/lib/utils";

const LABEL = "flex min-w-0 flex-1 flex-col gap-1 text-sm text-ink-soft";

/** What is shown stands in the address, so that a comparison can be kept as a bookmark. */
const SHOWN = "show";
const COMPARED = "with";

type CompareSelectProps = {candidates: Measurement[], onChoose: (id: string) => void};

/** Every other measurement in the home, by room. */
const CompareSelect = ({candidates, onChoose}: CompareSelectProps) => {
    const {t} = useTranslation();
    const rooms = groupByRoom([...new Set(candidates.map(({device}) => device))]);
    return <label className={LABEL}>
        {t("ui_new.history.compare")}
        <select value="" disabled={candidates.length === 0} onChange={(event) => onChoose(event.target.value)} className={cn(FIELD, "text-base")}>
            <option value="">{t("ui_new.history.compare_choose")}</option>
            {rooms.map((room) => <optgroup key={room.id} label={room.name ?? t("ui_new.history.no_room")}>
                {candidates.filter(({device}) => room.devices.includes(device)).map((entry) =>
                    <option key={idOf(entry)} value={idOf(entry)}>{entry.device.config.name}: {entry.name}</option>)}
            </optgroup>)}
        </select>
    </label>;
};

export const HistoryScreen = () => {
    const {t} = useTranslation();
    const {deviceId = ""} = useParams<{deviceId: string}>();
    const [search, setSearch] = useSearchParams();
    const {devices = {}} = useAllThings();
    const device = devices[deviceId];

    if (!device) {
        return <PageComponent title={t("ui_new.history.title")} to="/devices"><p className="text-ink-soft">{t("ui_new.device_detail.not_found")}</p></PageComponent>;
    }
    const own = measurementsOf(device, t);
    const selected = own.find(({key}) => key === search.get(SHOWN)) ?? own[0];
    const all = Object.values(devices).filter((entry) => entry.id === deviceId || isShown(entry)).flatMap((entry) => measurementsOf(entry, t));
    const chosen = selected ? [selected] : [];
    for (const id of search.getAll(COMPARED)) {
        const found = all.find((entry) => idOf(entry) === id);
        if (found && fits(chosen, found)) chosen.push(found);
    }
    const compared = chosen.slice(1);

    const show = (key: string, ids: string[]) => setSearch([[SHOWN, key], ...ids.map((id) => [COMPARED, id] as [string, string])], {replace: true});

    return <PageComponent title={device.config.name} subtitle={t("ui_new.history.title")} to={`/devices/${device.id}`}>
        {!selected && <p className="rounded-2xl bg-surface p-8 text-center text-ink-soft">{t("ui_new.history.no_capabilities")}</p>}
        {selected && <>
            <div className="flex flex-col gap-4 sm:flex-row">
                <label className={LABEL}>
                    {t("ui_new.history.capability")}
                    <select value={selected.key} onChange={(event) => show(event.target.value, compared.map(idOf))} className={cn(FIELD, "text-base")}>
                        {own.map((entry) => <option key={entry.key} value={entry.key}>{entry.name}</option>)}
                    </select>
                </label>
                <CompareSelect candidates={all.filter((entry) => fits(chosen, entry))} onChoose={(id) => show(selected.key, [...compared.map(idOf), id])}/>
            </div>
            {compared.length > 0 && <ul aria-label={t("ui_new.history.compared")} className="flex flex-wrap gap-2">
                {compared.map((entry) => {
                    const name = `${entry.device.config.name}: ${entry.name}`;
                    return <li key={idOf(entry)}>
                        <button type="button" aria-label={t("ui_new.history.compare_remove", {name})} onClick={() => show(selected.key, compared.filter((other) => other !== entry).map(idOf))}
                            className="inline-flex min-h-11 items-center gap-2 rounded-xl bg-surface px-3.5 text-left font-semibold">
                            {name}<X size={16} aria-hidden className="shrink-0"/>
                        </button>
                    </li>;
                })}
            </ul>}
            <section className="rounded-2xl bg-surface p-5 md:p-6">
                <CapabilityHistory measurements={chosen} title={compared.length > 0 ? t("ui_new.history.comparison") : selected.name}/>
            </section>
        </>}
    </PageComponent>;
};
