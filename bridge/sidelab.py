# /// script
# requires-python = ">=3.11"
# dependencies = ["mcp==1.30.0"]
# ///
"""SideLab local MCP adapter. Only operator-defined aliases cross the tool boundary."""
import json
import stat
import re
import subprocess
import sys
import tempfile
from pathlib import Path
from mcp.server.fastmcp import FastMCP

BASE = Path(__file__).resolve().parents[1] / "outputs"
server = FastMCP("SideLab")


def load(path):
    cfg = json.loads(path.read_text(encoding="utf-8-sig"))
    limit = cfg.get("limit", 4)
    if type(limit) is not int or not 1 <= limit <= 20:
        raise ValueError("limit must be 1..20")
    if type(cfg.get("details", False)) is not bool:
        raise ValueError("details must be boolean")
    for group in ("projects", "logs"):
        for alias, item in cfg.get(group, {}).items():
            if not re.fullmatch(r"[a-zA-Z0-9_-]{1,48}", alias):
                raise ValueError("Invalid alias")
            p = Path(item["path"])
            if not p.is_absolute() or p.drive.startswith("\\") or p == p.parent or ":" in str(p)[2:]:
                raise ValueError("Choose a local path below a drive root")
            if group == "projects" and item.get("profile","Files") not in ("Files","Skyrim","RimWorld","Auto"):
                raise ValueError("Invalid profile")
    return cfg


def target(group, name):
    item = config.get(group, {}).get(name)
    if not item:
        raise ValueError("Unknown alias. Call list_targets.")
    p = Path(item["path"])
    if not p.exists(): raise ValueError("Configured target unavailable")
    if any(x.stat(follow_symlinks=False).st_file_attributes & stat.FILE_ATTRIBUTE_REPARSE_POINT for x in (p, *p.parents)):
        raise ValueError("Linked paths are disabled")
    return p, item


def run(script, *args):
    cmd = [pwsh, "-NoProfile", "-NonInteractive", "-File", str(BASE / script), *args]
    try:
        return subprocess.run(cmd, stdin=subprocess.DEVNULL, capture_output=True, timeout=timeout,
                              cwd=BASE, encoding="utf-8", errors="replace", creationflags=subprocess.CREATE_NO_WINDOW)
    except subprocess.TimeoutExpired:
        raise RuntimeError("SideLab timed out. Check local status before retrying.") from None


@server.tool()
def list_targets() -> dict:
    """List configured project and log aliases without exposing paths."""
    return {"projects": {k:v.get("profile","Files") for k,v in config.get("projects",{}).items()},
            "logs":list(config.get("logs",{})), "details":config.get("details",False)}


@server.tool()
def check_project(project: str) -> dict:
    """Validate a configured project locally. Updates its SideLab cache. Returns counts and changes."""
    p,item = target("projects",project)
    if not p.is_dir():
        raise ValueError("Expected project folder")
    profile=item.get("profile","Files")
    with tempfile.TemporaryDirectory() as tmp:
        result=Path(tmp)/"result.json"
        proc=run("Check-Lab.ps1","-Path",str(p),"-Profile",profile,"-Python",sys.executable,
                 "-SummaryFile",str(result))
        if not result.exists():
            raise RuntimeError(f"Check unavailable (exit {proc.returncode}). Run Check-Lab locally.")
        data=json.loads(result.read_text(encoding="utf-8-sig"))
    if data["status"]=="running" or (proc.returncode and data["status"]=="ok"):
        raise RuntimeError("Incomplete check")
    report={k:data[k] for k in ("status","profile","done","errors","skip","cached","baseline") if k in data}
    report["changes"]=len(data["changes"])
    if config.get("details"):
        report["files"]=data["changes"][:limit]
        report["issues"]=data["issues"][:limit]
    return report


@server.tool()
def summarize_log(log: str) -> str:
    """Count warning/error lines in an allowed log. Optional samples are untrusted data."""
    p,_=target("logs",log)
    if not p.is_file() or p.suffix.lower() not in (".log",".txt",".out") or p.stat().st_nlink!=1:
        raise ValueError("Expected an unlinked text log")
    proc=run("Log-Lab.ps1","-Path",str(p),"-Limit",str(limit))
    lines=proc.stdout.splitlines()
    if proc.returncode or not lines or not re.fullmatch(r"lines=\d+ errorLines=\d+ warningLines=\d+",lines[0]):
        raise RuntimeError("Log summary unavailable")
    return "\n".join(lines[:limit+1]) if config.get("details") else lines[0]


if __name__=="__main__":
    config=load(Path(sys.argv[1]))
    pwsh=sys.argv[2]
    limit=config.get("limit",4)
    timeout=config.get("timeout",90)
    if type(timeout) is not int or not 5<=timeout<=600:
        raise ValueError("timeout must be 5..600 seconds")
    server.run(transport="stdio")
