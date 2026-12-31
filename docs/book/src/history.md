# History

The gateway keeps every change of a value of a device in its own database. Nothing has to be switched on.

| Question | Answer |
|---|---|
| What is kept? | Every number and every on/off value of a capability: temperature, setpoint, humidity, power, contacts, switches. Not the presses of buttons, which are no values. |
| How exactly? | Of a number the last value of a minute, as a meter may report every second. On/off to the moment. |
| How long? | For good. |
| What about the time before? | At the start, and once a day, the gateway takes over the controller's own records (`/data/capability`), at first up to ten years back, later what it missed while it was not running. The controller has records only of devices whose activities it records. |

## Energy

A meter's energy is added up by the controller for each quarter of an hour, day, month and year, with the costs if there
is a tariff. The gateway takes these sums over at the start and once a day: at first ten years of days, months and years
and 30 days of quarters of an hour, later only the last ones. Whatever a page asks the controller for is kept as well.

`GET /energy-history` asks the controller, adds what only the gateway still knows, and answers with that alone when the
controller does not answer. A sum only grows until its time is over, so of two for the same time the greater one counts.
Otherwise the day of a reset would lose what was counted before it. The sums belong to the number of the meter, which
stays the same after a reset. The costs are those of the tariff that held when the sum was taken over.

The controller has every reading of the **power** of a meter, but only for hours. For a day and longer the UI shows the
gateway's own record, one value a minute, which begins with the installation of a version that has the history.

The level of a battery still comes from the controller alone.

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
| `history_energy` | meter, flow (such as `supply`), step, time, kWh and costs |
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
