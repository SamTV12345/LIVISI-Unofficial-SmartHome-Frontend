/** A QR code needs a light border of at least four modules around it to be read. */
export const QR_QUIET_ZONE = 4;

/**
 * The dark modules of a QR code as one SVG path (`modules` is row by row, `1` dark), in module units
 * and shifted by the quiet zone. One square per module, so no QR library is needed.
 */
export const qrPath = (size: number, modules: string): string => {
    const squares: string[] = [];
    for (let index = 0; index < modules.length; index += 1) {
        if (modules[index] === "1") {
            squares.push(`M${(index % size) + QR_QUIET_ZONE},${Math.floor(index / size) + QR_QUIET_ZONE}h1v1h-1z`);
        }
    }
    return squares.join("");
};

/** Whether `modules` can be a square of `size` modules. */
export const isQrSquare = (size: number, modules: string) => size > 0 && modules.length === size * size && /^[01]+$/.test(modules);
