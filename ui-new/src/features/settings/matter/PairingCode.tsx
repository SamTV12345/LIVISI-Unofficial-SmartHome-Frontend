import {useTranslation} from "react-i18next";
import {QrCode} from "@/components/ui/QrCode";

export type Pairing = {manualCode: string, qrSize?: number | null, qrModules?: string | null};

/** The QR code to scan with the voice assistant's app, and under it the code to type if scanning fails. */
export const PairingCode = ({pairing, waiting}: {pairing: Pairing | null | undefined, waiting: boolean}) => {
    const {t} = useTranslation();
    if (!pairing) {
        return <p className="rounded-lg bg-gray-50 p-4 text-sm text-slate-500 dark:bg-slate-950 dark:text-slate-300">
            {waiting ? t("ui_new.matter.pairing_waiting") : t("ui_new.matter.pairing_select_first")}
        </p>;
    }
    return <div className="rounded-lg border border-cyan-100 bg-cyan-50/60 p-4 text-center dark:border-cyan-900 dark:bg-slate-950">
        <QrCode label={t("ui_new.matter.pairing_qr_label")} size={pairing.qrSize} modules={pairing.qrModules}/>
        <div className="mt-3 text-xs uppercase tracking-wide text-slate-500 dark:text-slate-400">{t("ui_new.matter.pairing_title")}</div>
        <div
            data-testid="matter-pairing-code"
            className="mt-1 select-all font-mono text-2xl font-semibold tracking-widest text-gray-900 dark:text-slate-100"
        >{pairing.manualCode}</div>
    </div>;
};
