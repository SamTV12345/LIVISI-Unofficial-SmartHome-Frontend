import {isQrSquare, QR_QUIET_ZONE, qrPath} from "@/lib/qrCode";

type QrCodeProps = {
    /** What a screen reader says instead. */
    label: string,
    size?: number | null,
    /** Row by row, `1` dark, as the gateway sends it. */
    modules?: string | null
};

/** A QR code the gateway has worked out; nothing when it sent none. */
export const QrCode = ({label, size, modules}: QrCodeProps) => {
    if (size == null || modules == null || !isQrSquare(size, modules)) {
        return null;
    }
    const side = size + 2 * QR_QUIET_ZONE;
    // Always dark on white, whatever the theme: scanners need the contrast.
    return <svg
        role="img"
        aria-label={label}
        viewBox={`0 0 ${side} ${side}`}
        shapeRendering="crispEdges"
        className="mx-auto h-56 w-56 max-w-full rounded-lg bg-surface"
    >
        <path d={qrPath(size, modules)} fill="#111827"/>
    </svg>;
};
