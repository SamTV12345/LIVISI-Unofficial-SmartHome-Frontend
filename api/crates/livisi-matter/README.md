# livisi-matter

Adapter: shows the devices selected for `matter` to Matter controllers (Alexa, Google Home, Apple Home).
The gateway is the Matter node (a bridge) and each selected device is a bridged endpoint.

Part of every build. Switched on and off in the settings (`PUT /exposure/matter`), kept in Postgres. `MATTER_ENABLED=true`
only decides how it starts the very first time; `MATTER_PORT`, default 5540, moves the port.

Nothing is opened or announced by mDNS until at least one device is selected for `matter`
(`PUT /exposure/matter/{device}`). Bridged so far: plugs and switches, lights (dimmable ones with a brightness) and window contacts. Thermostats and shutters are not offered yet. The pairing code is made
at random on first start and kept in Postgres (it is written to the log at start). The node
uses the Matter test vendor and test attestation, so controllers warn that the device is uncertified.

Not tested yet against a real controller.

## Finding out why a controller does not answer

Set `RUST_LOG=info,rs_matter_im=debug,rs_matter_transport=debug` to log every Matter message, sent and received.
A controller has the names and states only once `Subscription … primed` is logged for it. `Added subscription`
without that means it is still being sent the first report, or never confirmed it.
