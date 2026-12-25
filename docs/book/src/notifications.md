# Notifications

The scenarios of the original app sent push messages and SMS through a cloud that no longer exists. The gateway sends them itself: `Settings -> Notifications`.

## When a message is sent

A message hangs on one value of one device, for example "window is opened" or "temperature gets above 25 °C". It is sent when the value gets there, not while it stays there, and then pauses for the time you choose.

## Messages of a scenario

In a rule, tick `Send a message as well`, or choose the action `Only send a message`.

The controller cannot send anything itself. Every such message therefore has a state of its own on the controller, which the UI does not show. The rule switches it on for ten seconds, and the gateway sends the message when it sees that. If the gateway is not running at that moment, the message is lost. State and message are removed with the scenario, or when the rule no longer uses them. The same message is sent at most once a minute.

## Push

Push messages arrive on every device they were switched on for, also when the app is closed. They go through the push service of the browser's maker, which gets them encrypted and cannot read them.

- The page has to be opened over `https`.
- On an iPhone or iPad it has to be installed with "Add to Home Screen" first.
- The gateway needs to reach the internet over `https`.

The gateway makes its key by itself and keeps it in the database. If the database is lost, every device has to be switched on again.

## SMS

SMS are sent with your own account at [seven.io](https://www.seven.io), which charges for each one. The API key is stored in the database and never shown again. `SMS_URL` replaces the address `https://gateway.seven.io/api/sms`.

A message that could not be sent is tried again a few times; `Settings -> Events` shows what became of it.
