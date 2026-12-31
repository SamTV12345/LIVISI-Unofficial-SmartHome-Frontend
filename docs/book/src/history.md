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

## How the heating does

`GET /heating-report?days=30` and the page of each room tell what the history says about its heating. `/heating-report` in
the UI compares all rooms.

- **Minutes for 1 °C:** the middle of all times the target was raised by at least 1 °C and the room got to within 0.3 °C
  of it, within 8 hours and before the next change. It takes three of them. From it and from how warm the room usually is
  before, the page says when the heating would have to begin to be warm when the plan says so. The plan is not changed.
- **Heated with a window open:** as long as a contact in the room is open, the target is above the temperature and the
  controller has not turned the heating down (`windowReductionActive`). The first ten minutes of each time do not count.

The calculation is in `api/crates/livisi-history/src/heating.rs`.

### Heating early enough

The page of a room has a switch for it, off at first (`PUT /heating-report/{location}/preheat` with `{"enabled": true}`).
Every minute the gateway then looks at the next change of the room's plan. If that is a raise, and the time until then is
no longer than the room needs for it, it sets the target now. How long the room needs is the minutes for 1 °C times the
degrees that are missing at this moment, at most four hours.

- The plan on the controller stays as it is. Without the gateway everything goes on as planned.
- It begins once for each change. Whoever turns the heating down again is not overruled until the plan does it.
- It does not begin with a window open, nor while a thermostat of the room is on manual.
- Only the very next change counts, so it never begins before the change that comes before the raise.
- A plan for every other week is left alone, as only the controller knows which week it is.
- The times of the plan are taken as German time.

The decision is in `api/crates/livisi-preheat/src/domain.rs`, reading the plans in `api/src/preheat.rs`.
