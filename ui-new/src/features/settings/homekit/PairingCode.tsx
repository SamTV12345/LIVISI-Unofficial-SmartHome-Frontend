import {useTranslation} from "react-i18next";

export type Pairing = {manualCode: string};

/** The code to type into Apple Home's "Enter Code Manually" flow. No QR code: HAP's QR payload
 * is a tightly bit-packed format of its own that the gateway does not build (see the backend's
 * own notes on why); the manual code alone is enough to pair. */
export const PairingCode = ({pairing, waiting}: {pairing: Pairing | null | undefined, waiting: boolean}) => {
    const {t} = useTranslation();
    if (!pairing) {
        return <p className="rounded-lg bg-gray-50 p-4 text-sm text-slate-500 dark:bg-slate-950 dark:text-slate-300">
            {waiting ? t("ui_new.homekit.pairing_waiting") : t("ui_new.homekit.pairing_select_first")}
        </p>;
    }
    return <div className="rounded-lg border border-cyan-100 bg-cyan-50/60 p-4 text-center dark:border-cyan-900 dark:bg-slate-950">
        <div className="text-xs uppercase tracking-wide text-slate-500 dark:text-slate-400">{t("ui_new.homekit.pairing_title")}</div>
        <div
            data-testid="homekit-pairing-code"
            className="mt-1 select-all font-mono text-2xl font-semibold tracking-widest text-gray-900 dark:text-slate-100"
        >{pairing.manualCode}</div>
    </div>;
};
