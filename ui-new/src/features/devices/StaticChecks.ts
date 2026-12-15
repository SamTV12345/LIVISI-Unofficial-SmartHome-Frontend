import {Device} from "@/models/Device";
import {HEATING} from "@/lib/FieldConstants";

export const isHEATING = (thing: Device): boolean => {
    return thing.type ===  HEATING
}



export const HEATING_TEMPERATURE = "setpointTemperature"
export const CURRENT_TEMPERATURE = "temperature"
export const HUMIDITY = "humidity"
