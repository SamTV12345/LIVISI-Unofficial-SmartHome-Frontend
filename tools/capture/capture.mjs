#!/usr/bin/env node
// Führt durch die Originalapp einer SHC und zeichnet deren API-Aufrufe auf.
//   node capture.mjs --shc http://10.0.0.43
// Das rohe HAR (mit Zugangsdaten!) bleibt bei dir; nur das bereinigte HAR ist zum Weitergeben gedacht.

import {chromium} from "playwright";
import {createInterface} from "node:readline/promises";
import {mkdir, readFile, writeFile} from "node:fs/promises";
import {join} from "node:path";
import {sanitizeHar} from "./sanitize.mjs";
import {GUIDED_STEPS, VIEW_ROUTES} from "./steps.mjs";

const argument = (name, fallback) => {
    const at = process.argv.indexOf(`--${name}`);
    return at >= 0 ? process.argv[at + 1] : fallback;
};
const flag = (name) => process.argv.includes(`--${name}`);

const shc = (argument("shc", process.env.SHC_URL ?? "") || "").replace(/\/+$/, "");
if (!/^https?:\/\//.test(shc)) {
    console.error("Bitte die Adresse der SHC angeben, z. B.: node capture.mjs --shc http://10.0.0.43");
    process.exit(1);
}
const out = argument("out", `capture-${new Date().toISOString().replace(/[:.]/g, "-")}`);
const headless = flag("headless");
const rl = createInterface({input: process.stdin, output: process.stdout});
const wait = (text) => rl.question(`\n${text}\n→ Weiter mit Enter. `);

const log = [];
const mark = (id, event) => log.push({id, event, at: new Date().toISOString()});
const go = (page, route) => page.goto(`${shc}/#/${route}`, {waitUntil: "domcontentloaded"});

await mkdir(out, {recursive: true});
const rawPath = join(out, "roh-NICHT-WEITERGEBEN.har");
const browser = await chromium.launch({headless});
const context = await browser.newContext({
    recordHar: {path: rawPath, content: "embed", mode: "full"},
    viewport: {width: 1280, height: 900}
});
const page = await context.newPage();
const shot = (name) => page.screenshot({path: join(out, `${name}.png`), fullPage: true}).catch(() => undefined);

console.log(`Aufzeichnung nach ${out}/. Testobjekte heißen ZZ-…; lösche sie am Ende jedes Schritts wieder.`);
await page.goto(shc, {waitUntil: "domcontentloaded"});
await wait("Melde dich im geöffneten Browser bei der SHC an. Danach hier Enter drücken.");

console.log("\nAnsehen: " + VIEW_ROUTES.length + " Seiten werden automatisch geöffnet …");
for (const route of VIEW_ROUTES) {
    mark(`ansehen-${route}`, "start");
    await go(page, route);
    await page.waitForTimeout(2500);
    await shot(`ansehen-${route}`);
    mark(`ansehen-${route}`, "ende");
}

for (const [index, step] of GUIDED_STEPS.entries()) {
    mark(step.id, "start");
    await go(page, step.route);
    console.log(`\n=== Schritt ${index + 1}/${GUIDED_STEPS.length}: ${step.title} ===`);
    step.todo.forEach((line) => console.log(` - ${line}`));
    await wait("Fertig? (Wenn die App etwas nicht anbietet, überspringe es einfach.)");
    await shot(step.id);
    mark(step.id, "ende");
}

await context.close();
await browser.close();
rl.close();

await writeFile(join(out, "schritte.json"), JSON.stringify(log, null, 2));
const sanitized = sanitizeHar(JSON.parse(await readFile(rawPath, "utf8")));
await writeFile(join(out, "bereinigt.har"), JSON.stringify(sanitized, null, 2));
console.log(`\nFertig. ${sanitized.log.entries.length} API-Aufrufe in ${join(out, "bereinigt.har")}.`);
console.log(`Gib nur bereinigt.har, schritte.json und die PNGs weiter, nicht ${rawPath}.`);
console.log("Schau vorher kurz in bereinigt.har nach, ob etwas Persönliches drinsteht, das du nicht teilen willst.");
