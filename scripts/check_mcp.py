"""Optional developer smoke test using the Python MCP SDK and a disposable Git tree."""
import asyncio
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client


async def probe(binary, root):
    params = StdioServerParameters(command=str(binary), args=["mcp", "--stdio", "--root", str(root)])
    async with stdio_client(params) as (read, write), ClientSession(read, write) as session:
        hello = await session.initialize()
        print(hello.serverInfo)
        await session.send_ping()
        assert len((await session.list_tools()).tools) == 4

        async def call(name, **args):
            result = await session.call_tool("vibelint_" + name, args)
            assert not result.isError, result.content
            return result.structuredContent

        report = await call("scan", path=".")
        assert not report["findings"]
        code = root / "demo.py"
        code.write_text("def _spare():\n    return 1\n", encoding="utf-8")
        changed = await call("diff", path=".", base="HEAD")
        f = next(x for x in changed["findings"] if x["rule_id"] == "DEAD002")
        assert f["status"] == "introduced"
        await call("explain_rule", rule_id=f["rule_id"])
        await call("get_finding", report_id=changed["report_id"], finding_id=f["id"])
        code.write_text(code.read_text(encoding="utf-8") + "\nprint(_spare())\n", encoding="utf-8")
        assert not (await call("diff", path=".", base="HEAD"))["findings"]
        print("All four tools passed, including a change and repair.")


if __name__ == "__main__":
    with TemporaryDirectory() as td:
        root = Path(td).resolve()
        (root / "demo.py").write_text("value = 1\n", encoding="utf-8")
        (root / "vibelint.toml").write_text('entries = ["demo.py"]\n', encoding="utf-8")
        for command in (["init", "-q"], ["add", "."], ["-c", "user.name=Review", "-c",
                        "user.email=review@example.invalid", "commit", "-qm", "Baseline"]):
            subprocess.run(["git", *command], cwd=root, check=True)
        asyncio.run(probe(Path(sys.argv[1]).resolve(), root))
