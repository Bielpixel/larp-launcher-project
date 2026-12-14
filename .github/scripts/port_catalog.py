"""Build the launcher's public fallback catalog from official GitHub release assets."""
import json
import re
import subprocess
from pathlib import Path

from concurrent.futures import ThreadPoolExecutor

repo = "larpcity/larp"
tags = json.loads(subprocess.check_output(["gh","release","list","-R",repo,"--limit","500","--json","tagName,isDraft"]))
tags = [r["tagName"] for r in tags if not r["isDraft"] and re.fullmatch(r"v\d+\.\d+(?:\.\d+)?(?:-(?:amd|nvidia)(?:\.\d+)?)?(?:-rc\.\d+)?",r["tagName"])]
def read_release(tag):
    release = json.loads(subprocess.check_output(["gh","api","--cache","10m",f"repos/{repo}/releases/tags/{tag}"]))
    assets = [{k:a[k] for k in ("name","size","digest","browser_download_url","state")} for a in release["assets"]
              if re.search(r"-windows(?:-amd|-nvidia)?-(?:FULL|UPDATE)\.zip$",a["name"]) and a["state"]=="uploaded"]
    if assets and not release["draft"]:
        row = {k:release[k] for k in ("tag_name","published_at","draft","prerelease")}
        row.update(body=(release["body"] or "")[:24000],assets=assets)
        return row
with ThreadPoolExecutor(max_workers=3) as pool:
    rows = [r for r in pool.map(read_release,tags) if r]
if not rows:
    raise ValueError("Catálogo oficial vazio")
Path("port-releases.json").write_bytes(json.dumps(rows,ensure_ascii=False,separators=(",",":")).encode("utf-8"))
print(len(rows),"releases")
