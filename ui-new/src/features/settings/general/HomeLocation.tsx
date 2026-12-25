import {useState} from "react";
import {LocateFixed} from "lucide-react";
import {useTranslation} from "react-i18next";
import {PrimaryButton} from "@/components/ui/PrimaryButton";
import {Input} from "@/components/ui/TextInput";
import {locationOf, writeLocation} from "@/features/settings/general/homeSetup";

type Props = {value: string, onChange: (value: string) => void};

/** Where the home is. The controller works out sunrise and sunset from it. */
export const HomeLocation = ({value, onChange}: Props) => {
    const {t} = useTranslation();
    const [state, setState] = useState<"idle" | "asking" | "failed">("idle");
    const locate = () => {
        setState("asking");
        navigator.geolocation.getCurrentPosition(({coords}) => {
            setState("idle");
            onChange(writeLocation(coords));
        }, () => setState("failed"), {timeout: 15_000});
    };
    return <div className="space-y-2">
        <label className="block text-xs font-medium text-ink">{t("ui_new.general.location")}
            <Input value={value} placeholder="49.2,6.7" aria-invalid={value !== "" && !locationOf(value)} onChange={(event) => onChange(event.target.value)}/>
        </label>
        <p className="text-xs text-ink-soft">{t("ui_new.general.location_hint")}</p>
        {value !== "" && !locationOf(value) && <p role="alert" className="text-sm text-alarm-text">{t("ui_new.general.location_invalid")}</p>}
        {state === "failed" && <p role="alert" className="text-sm text-alarm-text">{t("ui_new.general.locate_failed")}</p>}
        {window.isSecureContext && "geolocation" in navigator && <PrimaryButton disabled={state === "asking"} onClick={locate}>
            <LocateFixed size={18} aria-hidden/>{t("ui_new.general.locate")}
        </PrimaryButton>}
    </div>;
};
