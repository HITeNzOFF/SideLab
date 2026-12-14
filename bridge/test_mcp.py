# /// script
# requires-python = ">=3.11"
# dependencies = ["mcp==1.30.0"]
# ///
import asyncio,json,sys,tempfile,os
from pathlib import Path
from mcp import ClientSession,StdioServerParameters
from mcp.client.stdio import stdio_client

def server(args):
    exe=os.environ.get("SIDELAB_TEST_EXE")
    if exe:
        return StdioServerParameters(command=exe,args=["mcp",args[-2]])
    return StdioServerParameters(command=sys.executable,args=args)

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
        async with stdio_client(server(args)) as streams:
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
async def desktop():
    args=["-I","-B",str(Path(__file__).with_name("sidelab.py")),sys.argv[2],sys.argv[1]]
    async with stdio_client(server(args)) as streams:
        async with ClientSession(*streams) as client:
            await client.initialize()
            tools={t.name for t in (await client.list_tools()).tools}
            async def controls():
                result=await client.call_tool("window_controls",{})
                assert not result.isError,result.content
                return json.loads(result.content[0].text)["controls"]
            rows=await controls()
            button=next(c for c in rows if c["Name"]=="Run test")
            if "window_action" not in tools:
                assert "window_image" not in tools
                print("PASS read-only session")
                return
            action={"action":"invoke","control":button["Control"],"name":"Wrong"}
            assert (await client.call_tool("window_action",action)).isError
            action["name"]="Run test"
            result=await client.call_tool("window_action",action)
            assert not result.isError and not json.loads(result.content[0].text)["FocusChanged"]
            assert any(c["Name"]=="Lab / Passed" for c in await controls())
            assert (await client.call_tool("window_image",{})).content[0].type=="image"
            if os.environ.get("SIDELAB_TEST_EXE"):
                for action,name,key,value in [("toggle","Preview","ToggleVerified",""),("set","Test field","Verified","Тест Lab 123"),("invoke","Native test","Dispatched","")]:
                    item=next(c for c in rows if c["Name"]==name)
                    result=await client.call_tool("window_action",dict(action=action,control=item["Control"],name=name,value=value))
                    assert not result.isError,(action,result.content)
                    data=json.loads(result.content[0].text)
                    assert data[key] and not data["FocusChanged"],data
                assert any(c["Name"]=="Native passed" for c in await controls())
                print("PASS toggle, Unicode edit, native TButton")
            print("PASS MCP controls, rejected wrong name, click, readback and screenshot")
asyncio.run(test() if len(sys.argv)==2 else desktop())
