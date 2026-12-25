import {describe, expect, it} from "vitest";
import {forgetWifiAction, restartAction, timeZoneAction, timeZones, updateAction, updateFor, versionOf} from "@/features/settings/controller/controllerSettings";
import type {Device} from "@/models/Device";

const controller = {id: "0", type: "SHCA", product: "core.RWE", config: {name: "SHC", firmwareVersion: "1.2", softwareVersion: "44.498", timeZone: "UTC"}} as unknown as Device;

describe("the controller", () => {
    it("is told what to do in the words of the original app", () => {
        const base = {id: expect.stringMatching(/^[0-9a-f]{32}$/), target: "/device/0", namespace: "core.RWE"};
        expect(restartAction(controller)).toEqual({...base, type: "Restart", params: {reason: {type: "Constant", value: "User requested to restart smarthome controller."}}});
        expect(updateAction(controller)).toEqual({...base, type: "TriggerSoftwareUpdate", params: {shcUpdateAction: {type: "Constant", value: "Update"}}});
        expect(timeZoneAction(controller, "UTC")).toEqual({...base, type: "SetTimeZone", params: {timeZone: {type: "Constant", value: "UTC"}}});
        expect(forgetWifiAction(controller)).toEqual({...base, type: "ForgetActiveNetwork", params: {}});
    });

    it("has an update only when it names another version than its own", () => {
        expect(versionOf(controller)).toBe("1.2-44.498");
        expect(updateFor(controller, "1.2-45.1")).toBe("1.2-45.1");
        for (const nothing of ["1.2-44.498", "", undefined, false]) expect(updateFor(controller, nothing)).toBeUndefined();
    });

    it("keeps a time zone that is not in the list", () => {
        expect(timeZones("W. Europe Standard Time")).toEqual(timeZones(undefined));
        expect(timeZones("Mars Standard Time")[0]).toEqual({id: "Mars Standard Time", label: "Mars Standard Time"});
        const ids = timeZones(undefined).map(({id}) => id);
        expect(new Set(ids).size).toBe(ids.length);
    });
});
