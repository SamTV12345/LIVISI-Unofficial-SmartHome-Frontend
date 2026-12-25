import {useTranslation} from "react-i18next";
import {useAllThings} from "@/app/allThings";
import {climateRooms, type WindowReduction} from "@/features/automation/roomPlans";

type Entry = {id: string, name: string};
type ChecksProps = {legend: string, entries: Entry[], chosen: string[], onChange: (chosen: string[]) => void};

/** Several of a list. */
export const Checks = ({legend, entries, chosen, onChange}: ChecksProps) =>
    <fieldset>
        <legend className="text-xl font-semibold tracking-tight">{legend}</legend>
        <div className="mt-3 divide-y overflow-hidden rounded-xl border">
            {entries.map(({id, name}) => <label key={id} className="flex min-h-12 items-center gap-3 px-4 py-2 text-ink">
                <input type="checkbox" className="size-5 shrink-0 accent-brand" checked={chosen.includes(id)}
                       onChange={(event) => onChange(event.target.checked ? [...chosen, id] : chosen.filter((other) => other !== id))}/>
                {name}
            </label>)}
        </div>
    </fieldset>;

type Props = {roomId?: string, value: WindowReduction, onChange: (value: WindowReduction) => void};

/** Which windows turn the heating of the room down. */
export const WindowReductionEditor = ({roomId, value, onChange}: Props) => {
    const {t} = useTranslation();
    const rooms = climateRooms(useAllThings());
    // What is already chosen stays in the list, even if the device was moved to another room since.
    const listed = (entries: (Entry & {room: string, here: boolean})[], chosen: string[]) =>
        entries.filter((entry) => entry.here || chosen.includes(entry.id)).map((entry) => ({id: entry.id, name: entry.here ? entry.name : `${entry.name} · ${entry.room}`}));
    const windows = rooms.flatMap((room) => room.windows.map((window) => ({...window, room: room.name, here: room.id === roomId})));
    const climates = rooms.map((room) => ({id: room.climate, name: room.name, room: room.name, here: room.id === roomId}));

    return <div className="space-y-6">
        <p className="text-ink-soft">{t("ui_new.window_reduction.explanation")}</p>
        <Checks legend={t("ui_new.window_reduction.windows")} entries={listed(windows, value.windows)} chosen={value.windows} onChange={(next) => onChange({...value, windows: next})}/>
        <Checks legend={t("ui_new.window_reduction.climates")} entries={listed(climates, value.climates)} chosen={value.climates} onChange={(next) => onChange({...value, climates: next})}/>
    </div>;
};
