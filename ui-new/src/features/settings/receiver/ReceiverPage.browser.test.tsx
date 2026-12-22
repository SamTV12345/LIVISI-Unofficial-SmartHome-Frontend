import {page} from "vitest/browser";
import {http, HttpResponse} from "msw";
import {afterEach, beforeEach, describe, expect, it} from "vitest";
import {queryClient} from "@/app/queryClient";
import {ReceiverPage} from "@/features/settings/receiver/ReceiverPage";
import {i18next} from "@/language/i18n";
import {aHome} from "@/test/devices";
import {renderPage} from "@/test/home";
import {worker} from "@/test/msw/browser";

const RECEIVER = {port: 5542, key: "ab".repeat(32), board: null, packets: []};
const BOARD = {address: "10.0.0.77", connectedAt: "2026-12-22T18:00:00Z", strongestDbm: -61, lost: 0};

describe("ReceiverPage", () => {
    let unmount: () => void = () => undefined;
    const show = (receiver: object | null) => {
        worker.use(http.get("/receiver", () => HttpResponse.json({receiver})));
        unmount = renderPage(aHome([]), "/settings/receiver", "/settings/receiver", <ReceiverPage/>);
    };
    beforeEach(async () => {
        await i18next.changeLanguage("de");
        queryClient.clear();
    });
    afterEach(() => unmount());

    it("says what to do when the port is not open", async () => {
        show(null);
        await expect.element(page.getByText(/RADIO_PORT/)).toBeInTheDocument();
    });

    it("waits for the receiver and has the key for it", async () => {
        show(RECEIVER);
        await expect.element(page.getByText(/5542/)).toBeInTheDocument();
        await page.getByText("Schlüssel anzeigen").click();
        await expect.element(page.getByText(RECEIVER.key)).toBeVisible();
    });

    it("shows what was heard, and the raw bytes where the checksum is wrong", async () => {
        show({...RECEIVER, board: BOARD, packets: [
            {number: 3, at: "2026-12-22T18:01:03Z", dbm: null, content: "beef", raw: "ffff"},
            {number: 2, at: "2026-12-22T18:01:02Z", dbm: -90, content: null, raw: "010203"},
            {number: 1, at: "2026-12-22T18:01:01Z", dbm: -64, content: "cafe", raw: "ffff"}
        ]});
        await expect.element(page.getByText("-61 dBm")).toBeInTheDocument();
        const [answer, newest, older] = page.getByRole("listitem").elements();
        expect(answer.textContent).toContain("beef");
        expect(answer.textContent).not.toContain("dBm");
        expect(newest.textContent).toContain("010203");
        expect(newest.textContent).toContain("Nicht lesbar");
        expect(older.textContent).toContain("cafe");
        expect(older.textContent).not.toContain("ffff");
    });
});
