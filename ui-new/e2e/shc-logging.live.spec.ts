import {expect, test} from "@playwright/test";

// Live-Test gegen die ECHTE SHC (nicht den Mock). Er prüft, dass die
// SetLoggingConfig-Action, die das Gateway baut, von der Zentrale akzeptiert
// wird (Typ/namespace/params stimmen). Läuft NUR, wenn die SHC-Env gesetzt ist,
// sonst wird er übersprungen — die normale Mock-Suite/CI bleibt unberührt.
//
// Lokal auf Samuels PC ausführen, Werte aus argocd-services/livisi:
//   SHC_URL=http://10.0.0.43:8080 \
//   SHC_CLIENT_BASIC=<base64("clientId:clientPass")> \
//   SHC_USER=admin SHC_PASSWORD=<pw> \
//   pnpm exec playwright test --config=playwright.live.config.ts
// (eigene Config ohne Mock/Gateway; nicht über die Standard-e2e-Suite laufen lassen.)
//
// Räumt nichts an der Zentrale dauerhaft um: das erhöhte Logging läuft nach
// EXPIRES_MINUTES von selbst wieder ab.

const SHC_URL = process.env.SHC_URL?.trim();
const SHC_CLIENT_BASIC = process.env.SHC_CLIENT_BASIC?.trim();
// The gateway trims username and password (models/token.rs), so mirror it here.
const SHC_USER = (process.env.SHC_USER ?? "admin").trim();
const SHC_PASSWORD = process.env.SHC_PASSWORD?.trim();
const EXPIRES_MINUTES = Number.parseInt(process.env.SHC_LOG_MINUTES ?? "5", 10);

const configured = Boolean(SHC_URL && SHC_CLIENT_BASIC && SHC_PASSWORD);

const actionId = () => crypto.randomUUID().replace(/-/g, "");

test.describe("SHC SetLoggingConfig (live)", () => {
    test.skip(!configured, "SHC_URL / SHC_CLIENT_BASIC / SHC_PASSWORD nicht gesetzt — Live-Test übersprungen.");

    test("the controller accepts the SetLoggingConfig action the gateway builds", async ({request}) => {
        // 1. Token holen (zweistufig: fester OAuth-Client als Basic + Passwort-Grant)
        const auth = await request.post(`${SHC_URL}/auth/token`, {
            headers: {authorization: `Basic ${SHC_CLIENT_BASIC}`},
            data: {grant_type: "password", username: SHC_USER, password: SHC_PASSWORD}
        });
        expect(auth.ok(), `auth/token fehlgeschlagen: ${auth.status()}`).toBeTruthy();
        const token = (await auth.json()).access_token as string;
        expect(token).toBeTruthy();
        const bearer = {authorization: `Bearer ${token}`};

        // 2. SHC-Device finden (Typ SHC/SHCA) → target
        const deviceResp = await request.get(`${SHC_URL}/device`, {headers: bearer});
        expect(deviceResp.ok()).toBeTruthy();
        const devices = (await deviceResp.json()) as Array<{id: string, type: string}>;
        const controller = devices.find((device) => device.type === "SHC" || device.type === "SHCA");
        expect(controller, "Kein SHC/SHCA-Device gefunden").toBeTruthy();

        // 3. Exakt die Action posten, die auch das Gateway baut
        const action = {
            id: actionId(),
            type: "SetLoggingConfig",
            namespace: "core.RWE",
            target: `/device/${controller!.id}`,
            params: {
                reason: {type: "Constant", value: "gateway-e2e"},
                expiresAfterMinutes: {type: "Constant", value: EXPIRES_MINUTES}
            }
        };
        const result = await request.post(`${SHC_URL}/action`, {headers: bearer, data: action});
        expect(result.ok(), `action fehlgeschlagen: ${result.status()} ${await result.text()}`).toBeTruthy();
        const body = await result.json();
        // Ein Livisi-Fehler trägt einen errorcode; ein akzeptiertes Ergebnis nicht.
        expect(body.errorcode, `Zentrale lehnte die Action ab: ${JSON.stringify(body)}`).toBeUndefined();

        // 4. Dasselbe für den CoSip-Addin (explizite Stufe, Verbose=0) — der Weg,
        //    über den der Geräte-Schlüsselaustausch geloggt wird.
        const cosip = {
            id: actionId(),
            type: "SetLoggingConfig",
            namespace: "CosipDevices.RWE",
            target: "/product/CosipDevices.RWE/1.0",
            params: {loggingLevel: {type: "Constant", value: 2}}
        };
        const cosipResult = await request.post(`${SHC_URL}/action`, {headers: bearer, data: cosip});
        expect(cosipResult.ok(), `CoSip-action fehlgeschlagen: ${cosipResult.status()} ${await cosipResult.text()}`).toBeTruthy();
        const cosipBody = await cosipResult.json();
        expect(cosipBody.errorcode, `Zentrale lehnte die CoSip-Action ab: ${JSON.stringify(cosipBody)}`).toBeUndefined();
    });
});
