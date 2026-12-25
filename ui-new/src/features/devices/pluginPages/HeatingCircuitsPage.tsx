import {useState} from "react";
import {useTranslation} from "react-i18next";
import {Checkbox} from "@/components/ui/CheckBox";
import {Choice, ChoiceList} from "@/components/ui/ChoiceList";
import {Notice} from "@/components/ui/Notice";
import {PrimaryButton} from "@/components/ui/PrimaryButton";
import {useAllThings} from "@/app/allThings";
import {apiQueryClient} from "@/lib/api/openapiClient";
import {type CircuitAssignment, circuitInteraction, climatesOf} from "@/features/devices/pluginPages/heatingCircuits";
import {GoOnWithout, NextButton, PageCard, SaveFailed, useTask, Working} from "@/features/devices/pluginPages/parts";
import type {PluginPageProps} from "@/features/devices/pluginPages/pluginForm";
import {useCapabilities, useConfigureCapability} from "@/features/devices/pluginPages/useCapabilities";

/** Floor heating: which kind of valves it has, and which circuits follow which room climate. */
export const HeatingCircuitsPage = ({form: {texts}, deviceId, onNext}: PluginPageProps) => {
    const {t} = useTranslation();
    const devices = useAllThings().devices ?? {};
    const valves = useCapabilities(deviceId);
    const configure = useConfigureCapability();
    const {mutateAsync: createInteraction} = apiQueryClient.useMutation("post", "/interaction");
    const {working, failed, run} = useTask();
    const [valveSaved, setValveSaved] = useState(false);
    const [assignment, setAssignment] = useState<CircuitAssignment>({});
    const [editing, setEditing] = useState<string | undefined>(undefined);
    const [unassigned, setUnassigned] = useState(false);

    if (!valves || working) {
        return <Working/>;
    }
    const setValveType = (valveType: "NormalClose" | "NormalOpen") => void run(async () => {
        for (const valve of valves) {
            await configure(valve.id, {valveType});
        }
        setValveSaved(true);
    });
    if (!valveSaved) {
        return <PageCard>
            <p>{texts.ValveSelectionTag}</p>
            {failed && <SaveFailed/>}
            <ChoiceList>
                <Choice label={texts.NormalClose} onSelect={() => setValveType("NormalClose")}/>
                <Choice label={texts.NormalOpen} onSelect={() => setValveType("NormalOpen")}/>
            </ChoiceList>
        </PageCard>;
    }

    const climates = climatesOf(devices);
    if (climates.length === 0) {
        return <PageCard title={texts.AddThermostat}>
            <p>{texts.AddThermostatText}</p>
            <NextButton onClick={() => onNext()}/>
        </PageCard>;
    }

    const circuitsOf = (climateId: string) => assignment[climateId] ?? [];
    if (editing) {
        const own = circuitsOf(editing);
        const taken = Object.entries(assignment).flatMap(([climateId, circuits]) => (climateId === editing ? [] : circuits));
        const toggle = (circuit: number, checked: boolean) => setAssignment({
            ...assignment,
            [editing]: checked ? [...own, circuit].sort((a, b) => a - b) : own.filter((other) => other !== circuit)
        });
        return <PageCard title={devices[editing]?.config.name}>
            <p>{texts.SelectDeselectTag}</p>
            <ul className="space-y-1">
                {valves.map((_valve, index) => index + 1).map((circuit) => <li key={circuit}>
                    <label className="flex min-h-12 items-center gap-3">
                        <Checkbox
                            checked={own.includes(circuit) || taken.includes(circuit)}
                            disabled={taken.includes(circuit)}
                            onCheckedChange={(checked) => toggle(circuit, checked === true)}
                        />
                        {t("ui_new.plugin_page.circuit", {number: circuit})}
                    </label>
                </li>)}
            </ul>
            <PrimaryButton filled onClick={() => setEditing(undefined)}>{t("ui_new.add_device.ok")}</PrimaryButton>
        </PageCard>;
    }

    if (unassigned) {
        return <PageCard title={texts.NoCircuitsAssigned}>
            <p>{texts.NoCircuitsAssignedText}</p>
            <PrimaryButton filled onClick={() => setUnassigned(false)}>{texts.AssignNow}</PrimaryButton>
            <PrimaryButton onClick={() => onNext()}>{texts.Continue}</PrimaryButton>
        </PageCard>;
    }

    const assigned = climates.filter((climate) => circuitsOf(climate.id).length > 0);
    const available = climates.filter((climate) => circuitsOf(climate.id).length === 0);
    const finish = () => {
        if (assigned.length === 0) {
            setUnassigned(true);
            return;
        }
        void run(async () => {
            await createInteraction({body: circuitInteraction(assignment, valves, devices, new Date())});
            onNext();
        });
    };
    return <PageCard>
        <p>{assigned.length > 0 ? texts.AddCircuitsText : texts.SelectRoomClimatText}</p>
        {[{title: texts.AssignedCircuitsClimatesTag, list: assigned}, {title: texts.AvailableClimatesTag, list: available}]
            .filter(({list}) => list.length > 0)
            .map(({title, list}) => <div key={title} className="space-y-2">
                <h2 className="font-semibold">{title}</h2>
                <ChoiceList>
                    {list.map((climate) => <Choice
                        key={climate.id}
                        label={[climate.config.name, climate.locationData?.config.name].filter(Boolean).join(" · ")}
                        detail={circuitsOf(climate.id).map((circuit) => t("ui_new.plugin_page.circuit", {number: circuit})).join(", ")}
                        onSelect={() => setEditing(climate.id)}
                    />)}
                </ChoiceList>
            </div>)}
        {failed && <>
            <Notice tone="alarm">{texts.SaveErrorMessage}</Notice>
            <GoOnWithout onNext={onNext}/>
        </>}
        <PrimaryButton filled onClick={finish}>{t("ui_new.add_device.done")}</PrimaryButton>
    </PageCard>;
};
