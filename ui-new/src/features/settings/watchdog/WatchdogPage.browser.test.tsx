import {page, userEvent} from "vitest/browser";
import {http, HttpResponse} from "msw";
import {createRoot, type Root} from "react-dom/client";
import {MemoryRouter} from "react-router-dom";
import {afterEach, beforeEach, expect, it} from "vitest";
import {WatchdogPage} from "@/features/settings/watchdog/WatchdogPage";
import {i18next} from "@/language/i18n";
import {worker} from "@/test/msw/browser";
import {TestProviders} from "@/test/renderWithProviders";

let root: Root | null = null;
const settings = {controller: true, devices: true, heating: true, push: true, sms: false, sentry: true};
const troubles = [
    {kind: "device", device: "d1", name: "Lampe", room: "Bad", since: "2026-12-31T10:00:00Z", told: true},
    {kind: "heating", device: "d2", name: "Raumklima", room: "Küche", since: "2026-12-31T10:00:00Z", told: false}
];

beforeEach(async () => {
    await i18next.changeLanguage("de");
    root = createRoot(document.body.appendChild(document.createElement("div")));
});

afterEach(() => {
    root?.unmount();
    root = null;
});

it("names what does not work and changes one setting at a time", async () => {
    const sent: unknown[] = [];
    worker.use(
        http.get("/watchdog", () => HttpResponse.json({settings, troubles})),
        http.put("/watchdog", async ({request}) => {
            const body = await request.json();
            sent.push(body);
            return HttpResponse.json({settings: body, troubles});
        })
    );
    root?.render(<TestProviders><MemoryRouter><WatchdogPage/></MemoryRouter></TestProviders>);
    await expect.element(page.getByRole("link", {name: "Lampe (Bad) ist nicht erreichbar"})).toHaveAttribute("href", "/devices/d1");
    await expect.element(page.getByRole("link", {name: "Raumklima (Küche) wird nicht warm"})).toBeInTheDocument();
    await userEvent.click(page.getByRole("switch", {name: "SMS"}));
    await expect.element(page.getByRole("switch", {name: "SMS"})).toBeChecked();
    expect(sent).toEqual([{...settings, sms: true}]);
});
