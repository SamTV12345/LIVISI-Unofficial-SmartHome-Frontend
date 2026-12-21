import {describe, expect, it} from "vitest";
import {isQrSquare, qrPath} from "@/lib/qrCode";

describe("qrCode", () => {
    it("draws only the dark modules, moved inside the quiet zone", () => {
        // 2 x 2 modules: dark at (0,0) and (1,1).
        expect(qrPath(2, "1001")).toBe("M4,4h1v1h-1zM5,5h1v1h-1z");
        expect(qrPath(2, "0000")).toBe("");
    });

    it("accepts only a square of ones and zeros", () => {
        expect(isQrSquare(2, "1001")).toBe(true);
        expect(isQrSquare(2, "100")).toBe(false);
        expect(isQrSquare(2, "10x1")).toBe(false);
        expect(isQrSquare(0, "")).toBe(false);
    });
});
