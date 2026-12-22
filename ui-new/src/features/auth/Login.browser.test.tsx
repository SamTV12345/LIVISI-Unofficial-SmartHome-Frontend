import {page, userEvent} from "vitest/browser";
import {http, HttpResponse} from "msw";
import {afterEach, beforeEach, describe, expect, it} from "vitest";
import {queryClient} from "@/app/queryClient";
import {LoginComponent} from "@/features/auth/Login";
import {i18next} from "@/language/i18n";
import {aHome} from "@/test/devices";
import {renderPage} from "@/test/home";
import {worker} from "@/test/msw/browser";
import "@/index.css";

/** How far two colours are apart, as WCAG counts it. */
const contrast = (element: Element, ground: Element) => {
    const canvas = document.createElement("canvas").getContext("2d", {willReadFrequently: true})!;
    const luminance = (color: string) => {
        canvas.fillStyle = color;
        canvas.fillRect(0, 0, 1, 1);
        const [r, g, b] = [...canvas.getImageData(0, 0, 1, 1).data].map((value) => {
            const part = value / 255;
            return part <= 0.04045 ? part / 12.92 : ((part + 0.055) / 1.055) ** 2.4;
        });
        return 0.2126 * r + 0.7152 * g + 0.0722 * b;
    };
    const [light, dark] = [luminance(getComputedStyle(element).color), luminance(getComputedStyle(ground).backgroundColor)].sort((a, b) => b - a);
    return (light + 0.05) / (dark + 0.05);
};

describe("LoginComponent", () => {
    let unmount: () => void = () => undefined;
    const show = () => {
        unmount = renderPage(aHome([]), "/login", "/login", <LoginComponent/>);
    };
    const logIn = async (password: string) => {
        await userEvent.fill(page.getByLabelText("Benutzername"), "samuel");
        await userEvent.fill(page.getByLabelText("Passwort"), password);
        await userEvent.click(page.getByRole("button", {name: "Anmelden"}));
    };

    beforeEach(async () => {
        await i18next.changeLanguage("de");
        queryClient.clear();
        sessionStorage.clear();
        localStorage.clear();
        worker.use(http.get("/api/server", () => HttpResponse.json({authMode: "basic", basicAuth: true, oidcConfigured: false})));
    });
    afterEach(() => {
        unmount();
        document.documentElement.classList.remove("dark");
    });

    it("says what is wrong and keeps the name", async () => {
        worker.use(http.post("/login", () => new HttpResponse("no", {status: 401})));
        show();
        await logIn("falsch");
        await expect.element(page.getByRole("alert")).toMatchTextContent("Anmeldung fehlgeschlagen");
        await expect.element(page.getByLabelText("Benutzername")).toHaveValue("samuel");
        expect(sessionStorage.getItem("auth")).toBeNull();
    });

    it("keeps the login only for as long as it was asked to", async () => {
        worker.use(http.post("/login", () => HttpResponse.text("ok")));
        show();
        await logIn("richtig");
        await expect.poll(() => sessionStorage.getItem("auth")).toBe(btoa("samuel:richtig"));
        expect(localStorage.getItem("auth")).toBeNull();
    });

    for (const theme of ["light", "dark"]) {
        it(`can be read in the ${theme} theme`, async () => {
            document.documentElement.classList.toggle("dark", theme === "dark");
            show();
            const name = page.getByLabelText("Benutzername");
            await expect.element(name).toBeInTheDocument();
            const card = name.element().closest(".bg-surface")!;
            expect(contrast(name.element().closest("label")!, card)).toBeGreaterThan(4.5);
            expect(contrast(name.element(), name.element())).toBeGreaterThan(4.5);
            const button = page.getByRole("button", {name: "Anmelden"}).element();
            expect(contrast(button, button)).toBeGreaterThan(4.5);
        });
    }
});
