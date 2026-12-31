# History

The gateway keeps every change of a value of a device in its own database. Nothing has to be switched on.

| Question | Answer |
|---|---|
| What is kept? | Every number and every on/off value of a capability: temperature, setpoint, humidity, power, contacts, switches. Not the presses of buttons, which are no values. |
| How exactly? | Of a number the last value of a minute, as a meter may report every second. On/off to the moment. |
| How long? | For good. |
| What about the time before? | At the start, and once a day, the gateway takes over the controller's own records (`/data/capability`), at first up to ten years back, later what it missed while it was not running. The controller has records only of devices whose activities it records. |

## After a reset of the controller

A reset gives every device a new id. A series therefore belongs to the serial number of the device and the kind of the
capability (`914110008296.TemperatureSensor`) and goes on when the device is added again. Two cases have only the id and
begin anew: a device with several capabilities of the same kind, and virtual devices like the room climate, whose serial
number is new as well.

## Reading it

`GET /history?capability=<id>&property=temperature&start=…&end=…` answers with `[{"time": …, "value": …}]`.

A value holds until the next change, so the answer begins with what held at `start` and ends with what holds at `end`.
Up to two days it has every reading, for longer periods means: 15 minutes for a week, an hour for a month, half a day
for a year.

## Tables

| Table | Content |
|---|---|
| `history_series` | a number for each origin and property |
| `history_readings` | series, time, value |
| `history_taken_over` | up to when the controller's records are in it |
