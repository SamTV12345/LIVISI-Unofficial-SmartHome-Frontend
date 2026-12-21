import {useTranslation} from "react-i18next";
import {isQrSquare, QR_QUIET_ZONE, qrPath} from "@/features/settings/matter/matterModel";

// `qrSize`/`qrModules` are optional on the wire because the same pairing shape is shared with
// HomeKit, whose pairing has no QR code of its own (see the backend's `ExposurePairingDoc`).
export type Pairing = {manualCode: string, qrSize?: number | null, qrModules?: string | null};

/** The QR code to scan with the voice assistant's app, and under it the code to type if scanning fails. */
export const PairingCode = ({pairing, waiting}: {pairing: Pairing | null | undefined, waiting: boolean}) => {
    const {t} = useTranslation();
    if (!pairing) {
        return <p className="rounded-lg bg-gray-50 p-4 text-sm text-slate-500 dark:bg-slate-950 dark:text-slate-300">
            {waiting ? t("ui_new.matter.pairing_waiting") : t("ui_new.matter.pairing_select_first")}
        </p>;
    }
    const side = (pairing.qrSize ?? 0) + 2 * QR_QUIET_ZONE;
    return <div className="rounded-lg border border-cyan-100 bg-cyan-50/60 p-4 text-center dark:border-cyan-900 dark:bg-slate-950">
        {pairing.qrSize != null && pairing.qrModules != null && isQrSquare(pairing.qrSize, pairing.qrModules) && (
            // Always dark on white, whatever the theme: scanners need the contrast.
            <svg
                role="img"
                aria-label={t("ui_new.matter.pairing_qr_label")}
                data-testid="matter-pairing-qr"
                viewBox={`0 0 ${side} ${side}`}
                shapeRendering="crispEdges"
                className="mx-auto h-56 w-56 max-w-full rounded-lg bg-white"
            >
                <path d={qrPath(pairing.qrSize, pairing.qrModules)} fill="#111827"/>
            </svg>
        )}
        <div className="mt-3 text-xs uppercase tracking-wide text-slate-500 dark:text-slate-400">{t("ui_new.matter.pairing_title")}</div>
        <div
            data-testid="matter-pairing-code"
            className="mt-1 select-all font-mono text-2xl font-semibold tracking-widest text-gray-900 dark:text-slate-100"
        >{pairing.manualCode}</div>
    </div>;
};
