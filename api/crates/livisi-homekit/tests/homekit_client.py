"""A HomeKit controller for client_tests.rs, built on aiohomekit as Home Assistant uses it.

None of our own protocol code is involved, so it notices when both sides of our own tests share a
mistake. It reads one JSON command per line from stdin and answers each with one line on stdout:
{"ok": result} or {"error": "ExceptionName"}.
"""

import asyncio
import json
import sys
from types import SimpleNamespace

from aiohomekit.characteristic_cache import CharacteristicCacheMemory
from aiohomekit.controller.ip.discovery import IpDiscovery
from aiohomekit.model.categories import Categories
from aiohomekit.model.feature_flags import FeatureFlags
from aiohomekit.model.status_flags import StatusFlags
from aiohomekit.zeroconf import HomeKitService

HOST = "127.0.0.1"


class Client:
    def __init__(self, port):
        self.port = port
        self.controller = SimpleNamespace(
            pairings={}, _char_cache=CharacteristicCacheMemory()
        )
        self.pairing = None
        self.events = asyncio.Queue()
        self.lost = asyncio.Event()

    async def pair(self, code):
        service = HomeKitService(
            name="bridge",
            id="00:00:00:00:00:00",
            model="",
            feature_flags=FeatureFlags(0),
            status_flags=StatusFlags.UNPAIRED,
            config_num=1,
            state_num=1,
            category=Categories.BRIDGE,
            protocol_version="1.1",
            type="_hap._tcp.local.",
            address=HOST,
            addresses=[HOST],
            port=self.port,
        )
        discovery = IpDiscovery(self.controller, service)
        try:
            finish = await discovery.async_start_pairing("bridge")
            self.pairing = await finish(code)
        finally:
            await discovery.close()
        self.pairing.dispatcher_connect(self.on_event)

    def on_event(self, event):
        # An empty one says that the connection is back.
        if not event:
            self.lost.set()
        for (aid, iid), change in event.items():
            self.events.put_nowait([aid, iid, change.get("value")])

    async def accessories(self):
        """aid -> name"""
        found = await self.pairing.list_accessories_and_characteristics()
        return {
            str(accessory["aid"]): next(
                characteristic["value"]
                for service in accessory["services"]
                for characteristic in service["characteristics"]
                if characteristic["type"].startswith("00000023")
            )
            for accessory in found
        }

    async def read(self, aid, iid):
        result = await self.pairing.get_characteristics([(aid, iid)])
        return result[(aid, iid)]

    async def write(self, aid, iid, value):
        """The failed characteristics; empty when all is well."""
        failed = await self.pairing.put_characteristics([(aid, iid, value)])
        self.events = asyncio.Queue()  # aiohomekit reports its own writes as events, too
        return [status["status"] for status in failed.values()]

    async def subscribe(self, aid, iid):
        failed = await self.pairing.subscribe([(aid, iid)])
        return [status["status"] for status in (failed or {}).values()]

    async def event(self):
        return await self.events.get()

    async def reconnected(self):
        """Waits until the bridge closed the connection and took a new one."""
        await self.lost.wait()

    async def forget_reconnects(self):
        self.lost.clear()

    async def pairings(self):
        return [pairing["controllerType"] for pairing in await self.pairing.list_pairings()]

    async def unpair(self):
        await self.pairing.remove_pairing(self.pairing.pairing_data["iOSPairingId"])


async def main():
    client = Client(int(sys.argv[1]))
    loop = asyncio.get_running_loop()
    print(json.dumps({"ok": "ready"}), flush=True)
    while line := await loop.run_in_executor(None, sys.stdin.readline):
        command, *arguments = json.loads(line)
        try:
            async with asyncio.timeout(30):
                answer = {"ok": await getattr(client, command)(*arguments)}
        except Exception as error:  # the test decides what an error means
            print(f"{command}: {error!r}", file=sys.stderr)
            answer = {"error": type(error).__name__}
        print(json.dumps(answer), flush=True)


asyncio.run(main())
