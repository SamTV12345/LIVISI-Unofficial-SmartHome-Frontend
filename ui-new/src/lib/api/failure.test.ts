import {beforeAll, describe, expect, it} from "vitest";
import {reasonOf, refusalOf} from "@/lib/api/failure";
import {ApiError} from "@/lib/api/openapiClient";
import {i18next} from "@/language/i18n";

const refused = (body: object, status = 502) => new ApiError(status, JSON.stringify(body));

describe("why something failed", () => {
    beforeAll(async () => {
        await i18next.changeLanguage("de");
    });

    it("explains a code of the controller and keeps what it says about this request", () => {
        expect(reasonOf(refused({error: "…", errorcode: 3001, description: "Request content invalid", messages: ["volatile: object expected"]})))
            .toBe("Die Zentrale akzeptiert diese Angaben nicht. (Code 3001)\nvolatile: object expected");
    });

    it("shows the words of the controller for a code nobody has explained yet", () => {
        expect(reasonOf(refused({errorcode: 9999, description: "Coffee is empty", messages: []}))).toBe("Coffee is empty (Code 9999)");
        expect(reasonOf(refused({errorcode: 9999}))).toBe("Die Zentrale hat das abgelehnt. (Code 9999)");
    });

    it("tells apart who did not answer", () => {
        expect(reasonOf(refused({error: "connection refused"}))).toMatch(/^Die Zentrale antwortet nicht/);
        expect(reasonOf(refused({error: "Interactions is not available in standalone mode yet"}, 501))).toBe("Das kann das Gateway ohne Zentrale noch nicht.");
        expect(reasonOf(new ApiError(424, JSON.stringify({error: "No credit left."})))).toBe("No credit left.");
        expect(reasonOf(new ApiError(500, "<html>"))).toBe("Das Gateway hat mit dem Fehler 500 geantwortet.");
        expect(reasonOf(new DOMException("signal timed out", "TimeoutError"))).toMatch(/zu lange/);
        expect(reasonOf(new TypeError("Failed to fetch"))).toMatch(/^Keine Verbindung zum Gateway/);
        expect(reasonOf(new Error("?"))).toBeUndefined();
    });

    it("finds no refusal where the controller has said nothing", () => {
        expect(refusalOf(refused({error: "x"}))).toBeUndefined();
        expect(refusalOf(new Error("x"))).toBeUndefined();
    });
});
