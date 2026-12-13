# /// script
# requires-python = ">=3.11"
# dependencies = ["mcp==1.30.0"]
# ///
import asyncio,json,sys,tempfile
from pathlib import Path
from mcp import ClientSession,StdioServerParameters
from mcp.client.stdio import stdio_client

async def test():
    with tempfile.TemporaryDirectory(prefix="SideLab test ") as folder:
        root=Path(folder)
        cfg=root/"config.json"
        project=root/"Проба"
        project.mkdir()
        (project/"ok.json").write_text("{}")
        log=root/"build.log"
        log.write_text("warning: private sample\nerror: bad\n")
        cfg.write_text(json.dumps({"projects":{"demo":{"path":str(project)}},"logs":{"build":{"path":str(log)}}}))
        args=["-I","-B",str(Path(__file__).with_name("sidelab.py")),str(cfg),sys.argv[1]]
        async with stdio_client(StdioServerParameters(command=sys.executable,args=args)) as streams:
            async with ClientSession(*streams) as client:
                await client.initialize()
                assert len((await client.list_tools()).tools)==3
                async def call(name,**kwargs):
                    r=await client.call_tool(name,kwargs)
                    assert not r.isError,r.content
                    return r.content[0].text
                print(await call("list_targets"))
                report=json.loads(await call("check_project",project="demo"))
                assert report["status"]=="ok",report
                assert json.loads(await call("check_project",project="demo"))["cached"]==1
                (project/"bad.xml").write_text("<bad>")
                report=await call("check_project",project="demo")
                assert json.loads(report)["errors"]==1 and "bad.xml" not in report
                assert await call("summarize_log",log="build")=="lines=2 errorLines=1 warningLines=1"
                assert (await client.call_tool("summarize_log",{"log":"../build"})).isError
                print("PASS stdio, discovery, validation, cache, redaction, alias rejection")
asyncio.run(test())
