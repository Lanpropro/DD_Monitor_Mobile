"""MCP for isolated Windows GPUI fixtures. No host IPC, desktop input or live mode."""
import asyncio
import json
import subprocess
import sys
import tempfile
from contextlib import asynccontextmanager
from pathlib import Path
from typing import Literal

from mcp.server.fastmcp import FastMCP, Image


class Preview:
    def __init__(self):
        self.lock = asyncio.Lock()
        self.process = None
        self.directory = None

    async def close(self):
        process, self.process = self.process, None
        if process is not None:
            process.stdin.close()
            try:
                await asyncio.wait_for(process.wait(), 4)
            except TimeoutError:
                process.kill()
                await process.wait()
        if self.directory:
            self.directory.cleanup()
            self.directory = None

    async def request(self, op, *, reset=None, **args):
        async with self.lock:
            if reset or self.process is None:
                await self.close()
                self.directory = tempfile.TemporaryDirectory(prefix="dd-mobile-fixture-")
                self.process = await asyncio.create_subprocess_exec(
                    str(Path(sys.argv[1]).resolve(strict=True)), reset or "tablet",
                    cwd=self.directory.name, creationflags=subprocess.CREATE_NO_WINDOW,
                    stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                )
            p = self.process
            try:
                p.stdin.write((json.dumps(dict(op=op, **args)) + "\n").encode())
                await p.stdin.drain()
                line = await asyncio.wait_for(p.stdout.readline(), 20)
                if not line:
                    raise RuntimeError("Offline GPUI renderer exited")
                state = json.loads(line)
            except (OSError, TimeoutError, ValueError, RuntimeError, asyncio.CancelledError):
                await self.close()
                raise
            if "error" in state:
                raise ValueError(state["error"])
            if op == "capture":
                return Image(data=(Path(self.directory.name) / "frame.png").read_bytes(), format="png")
            return state


preview = Preview()


@asynccontextmanager
async def lifetime(_server):
    try:
        yield {}
    finally:
        await preview.close()


server = FastMCP("DD Monitor Mobile GPUI", lifespan=lifetime)


@server.tool()
async def reset_preview(viewport: Literal["tablet", "portrait", "phone"] = "tablet") -> dict:
    """Start a new isolated offline sample wall. Discards only this session's temporary fixture."""
    return await preview.request("state", reset=viewport)


@server.tool()
async def get_state() -> dict:
    """Return page, logical viewport, pixel scale, slots, follow order, filters and dialog state."""
    return await preview.request("state")


@server.tool()
async def open_page(name: Literal["wall", "follows", "mine"]) -> dict:
    """Select a main page of the isolated GPUI preview."""
    return await preview.request("page", name=name)


@server.tool()
async def capture_preview() -> Image:
    """Render just the offline app scene to PNG. Divide image coordinates by state.scale for taps."""
    return await preview.request("capture")


@server.tool()
async def tap(x: float, y: float) -> dict:
    """Tap at logical coordinates relative to the offline GPUI client area."""
    return await preview.request("tap", x=x, y=y)


@server.tool()
async def hold(x: float, y: float, to: tuple[float, float] | None = None, touch: bool = True) -> dict:
    """Hold and release inside GPUI. Set to=[x,y] to drag, touch=false for Windows pointer input."""
    return await preview.request("hold", x=x, y=y, to=to, touch=touch)


@server.tool()
async def submit_text(value: str) -> dict:
    """Enter sample text in the current preview input and submit. Does not use the clipboard."""
    return await preview.request("text", value=value)


@server.tool()
async def back() -> dict:
    """Go back one step inside the preview."""
    return await preview.request("back")


if __name__ == "__main__":
    server.run(transport="stdio")
