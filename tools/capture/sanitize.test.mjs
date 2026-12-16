import test from "node:test";
import assert from "node:assert/strict";
import {isSecretKey, redactJsonText, sanitizeHar} from "./sanitize.mjs";

const entry = (url, {method = "GET", mime = "application/json", body = "{}", post, headers = []} = {}) => ({
    startedDateTime: "2026-12-16T20:00:00Z", time: 1,
    request: {method, url, httpVersion: "HTTP/1.1", headers, queryString: [], cookies: [], postData: post && {mimeType: "application/json", text: post}},
    response: {status: 200, statusText: "OK", httpVersion: "HTTP/1.1", headers: [{name: "Set-Cookie", value: "a=b"}], cookies: [], content: {size: 1, mimeType: mime, text: body}},
    timings: {}
});
const har = (...entries) => ({log: {version: "1.2", creator: {name: "t", version: "1"}, entries}});

test("Geheimnisse und persönliche Daten werden in JSON geschwärzt, die Form bleibt", () => {
    const out = JSON.parse(redactJsonText(JSON.stringify({type: "Lamp", password: "x", nested: {serialNumber: "123", pin: "1", name: "Küche"}, list: [{token: "t", id: 1}]})));
    assert.deepEqual(out, {type: "Lamp", password: "<geschwärzt>", nested: {serialNumber: "<geschwärzt>", pin: "<geschwärzt>", name: "Küche"}, list: [{token: "<geschwärzt>", id: 1}]});
});

test("Schlüsselnamen werden nicht zu großzügig erkannt", () => {
    for (const harmless of ["type", "platform", "latest", "machine", "keyboard", "id"]) assert.equal(isSecretKey(harmless), false, harmless);
    for (const secret of ["password", "authToken", "serialNumber", "latitude", "macAddress", "PIN", "key"]) assert.equal(isSecretKey(secret), true, secret);
});

test("Text, der kein JSON ist, wird nicht durchgereicht", () => {
    assert.equal(redactJsonText("geheim=1"), "<geschwärzt>");
    assert.equal(redactJsonText(""), "");
});

test("Header mit Zugangsdaten, Cookies, statische Dateien und die Anmeldung fallen weg", () => {
    const out = sanitizeHar(har(
        entry("http://shc:8080/device", {headers: [{name: "Authorization", value: "Basic abc"}, {name: "Accept", value: "*/*"}], body: '[{"serialNumber":"1","type":"PSS"}]'}),
        entry("http://shc/main.js", {mime: "application/javascript", body: "var a"}),
        entry("http://shc/images/a.svg", {mime: "image/svg+xml", body: "<svg/>"}),
        entry("http://shc:8080/auth/token", {method: "POST", body: '{"token":"x"}'})
    ));
    assert.equal(out.log.entries.length, 1);
    const [only] = out.log.entries;
    assert.deepEqual(only.request.headers, [{name: "Accept", value: "*/*"}]);
    assert.deepEqual(only.response.headers, []);
    assert.equal(only.response.content.text, '[{"serialNumber":"<geschwärzt>","type":"PSS"}]');
});

test("Anfragekörper und Query-Parameter werden geschwärzt", () => {
    const [only] = sanitizeHar(har(entry("http://shc:8080/user?apiKey=abc&limit=2", {method: "POST", post: '{"accountName":"ich","rights":["a"]}'}))).log.entries;
    assert.match(only.request.url, /apiKey=%3Cgeschw%C3%A4rzt%3E/);
    assert.match(only.request.url, /limit=2/);
    assert.equal(only.request.postData.text, '{"accountName":"<geschwärzt>","rights":["a"]}');
});

test("base64-Antworten werden zuerst gelesen", () => {
    const encoded = Buffer.from('{"password":"x","a":1}').toString("base64");
    const input = entry("http://shc:8080/x", {body: encoded});
    input.response.content.encoding = "base64";
    assert.equal(sanitizeHar(har(input)).log.entries[0].response.content.text, '{"password":"<geschwärzt>","a":1}');
});
