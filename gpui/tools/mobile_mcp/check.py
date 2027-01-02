"""Exercise two independent MCP sessions with only bundled rooms."""
import asyncio
import base64
import json
from contextlib import asynccontextmanager
from pathlib import Path
import struct
import sys

from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client


@asynccontextmanager
async def session():
    params = StdioServerParameters(
        command=sys.executable,
        args=[str(Path(__file__).with_name("server.py")), str(Path(sys.argv[1]).resolve())],
    )
    async with stdio_client(params) as io, ClientSession(*io) as client:
        await client.initialize()
        tools = {t.name for t in (await client.list_tools()).tools}
        assert tools == {"open_page", "get_state", "capture_preview", "tap", "hold",
                         "submit_text", "back", "reset_preview"}

        async def call(tool, **args):
            result = await client.call_tool(tool, args)
            assert not result.isError, result.content
            if tool == "capture_preview":
                return base64.b64decode(result.content[0].data)
            return result.structuredContent or json.loads(result.content[0].text)

        yield call


async def main():
    async with session() as a, session() as b:
        wall, follows = await asyncio.gather(a("get_state"), b("open_page", name="follows"))
        assert wall["offline"] and follows["offline"]
        assert wall["page"] == "Wall" and follows["page"] == "Follows"
        assert wall["viewport"] == [1280, 800]
        png = await b("capture_preview")
        assert png.startswith(b"\x89PNG") and len(png) > 10000
        dims = struct.unpack(">II", png[16:24])
        assert dims == tuple(round(n * follows["scale"]) for n in follows["viewport"])
        assert (await a("hold", x=417, y=223, to=[1050, 119], touch=False))["slots"][:2] == [1002, 1001]
        assert (await b("get_state"))["slots"][:2] == [1001, 1002]

        assert (await b("tap", x=1235, y=93))["follows"]["filters_open"]
        assert (await b("tap", x=195, y=143))["follows"]["status"] == "Live"
        assert (await b("tap", x=1210, y=143))["follows"]["status"] == "All"
        await b("back")
        assert (await b("tap", x=1180, y=155))["follows"]["sort_open"] == 0
        assert (await b("tap", x=255, y=205))["follows"]["sorts"] == ["Frequent"]
        names = follows["follows"]["visible"]
        dragged = await b("hold", x=180, y=235, to=[490, 235])
        assert dragged["follows"]["visible"] == [names[1], names[0], *names[2:]]
        assert dragged["follows"]["sorts"] == ["Custom"]
        assert (await b("hold", x=180, y=235))["dialog"].startswith("Details")
        await b("back")
        assert (await b("tap", x=800, y=233))["dialog"] == "Place"
        confirm = await b("tap", x=500, y=355)
        assert confirm["dialog"].startswith("Replace") and confirm["slots"][0] == 1001
        placed = await b("tap", x=845, y=500)
        assert placed["page"] == "Wall" and placed["slots"][0] == 1003

        await b("open_page", name="follows")
        assert (await b("tap", x=72, y=93))["input"]
        assert not (await b("back"))["input"]
        assert (await b("tap", x=72, y=93))["input"]
        created = (await b("submit_text", value="游戏"))["follows"]
        assert created["groups"][-1] == "游戏" and created["group"] == {"Folder": 1}
        assert (await b("tap", x=155, y=93))["follows"]["group"] == "All"
        assert (await b("tap", x=1185, y=93))["page"] == "Mine"
        assert (await b("tap", x=1156, y=145))["follows"]["columns"] == 5
        assert not (await b("tap", x=1217, y=401))["follows"]["platform_icon"]
        assert (await a("get_state"))["follows"] == wall["follows"]
        fresh = await b("reset_preview", viewport="phone")
        assert fresh["viewport"] == [412, 892] and fresh["follows"] == wall["follows"]
        print("PASS: two sessions, PNG, gestures, filters, sorting, replace, groups, settings, reset")


if __name__ == "__main__":
    asyncio.run(main())
