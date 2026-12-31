# Watchdog

Every minute the gateway looks whether everything works, and sends one message when something does not, and one when it is
over. `Settings -> Watchdog` shows what does not work right now, what is watched and how messages are sent.

| Watched | A message comes when |
|---|---|
| Controller | it has not answered for 10 minutes; a restart is shorter |
| Devices | the controller has not reached a device for 2 hours (`isReachable` in `/device/states`) |
| Heating | a room is at least 1.5 °C too cold for 3 hours and did not get 0.3 °C warmer in that time. An open window (`windowReductionActive`) does not count, nor does a target that was just raised. |

That a device sends nothing is no sign of trouble: a window contact that nobody opens is silent for weeks. The controller
hears from every device regularly and notices when one is gone, so the watchdog goes by that.

Several devices at once, after a power cut for example, are told in one message. What was told is kept in the table
`watchdog`, so a restart of the gateway does not tell it again.

Messages go out as push, as SMS (see [Notifications](./notifications.md)) and through the provider of
[sentry mode](./sentry_mode.md), also while that is off. SMS are off at first, as they cost money.

The rules are in `api/crates/livisi-watchdog/src/domain.rs`.
