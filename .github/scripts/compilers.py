"""Find official Windows builds exposed by the launcher and read their build identity."""
import hashlib
import io
import json
import os
import re
import subprocess
import sys
import zipfile
from pathlib import Path


def api(path):
    return json.loads(subprocess.check_output(["gh", "api", "--paginate", "--slurp", path]))


def discover():
    upstream = api("repos/larpcity/larp/releases?per_page=100")
    latest = json.loads(subprocess.check_output(["gh", "api", "repos/larpcity/larp/releases/latest"]))
    if all(release["id"] != latest["id"] for page in upstream for release in page):
        upstream.append([latest])
    known = {r["tag_name"] for page in upstream for r in page}
    catalog = json.loads(Path("port-releases.json").read_text(encoding="utf-8"))
    upstream.append([r for r in catalog if r["tag_name"] not in known])
    target = os.environ.get("TARGET_TAG", "")
    existing = {}
    for page in api("repos/Bielpixel/larp-launcher-project/releases?per_page=100"):
        for release in page:
            if not release["draft"]:
                existing[release["tag_name"]] = release["assets"]
    result = []
    for page in upstream:
        for release in page:
            tag = release["tag_name"]
            if target and tag != target:
                continue
            m = re.fullmatch(r"v(\d+)\.(\d+)\.(\d+)(?:-(?:amd|nvidia)(?:\.\d+)?)?(?:-rc\.\d+)?", tag)
            if release["draft"] or not m or tuple(map(int, m.groups())) < (1, 3, 0):
                continue
            for asset in release["assets"]:
                m = re.fullmatch(r"larp-(v[\d.]+(?:-(?:amd|nvidia)(?:\.\d+)?)?(?:-rc\.\d+)?)-windows(-amd|-nvidia)?-UPDATE\.zip", asset["name"])
                if not m or m[1] not in {tag, tag + "-amd"} or asset["state"] != "uploaded":
                    continue
                channel = "amd" if m[2] == "-amd" else "nvidia"
                key = f"compiler-{channel}-{tag}"
                digest = asset.get("digest") or ""
                if not re.fullmatch("sha256:[a-f0-9]{64}", digest):
                    raise ValueError("Missing official SHA-256 for " + asset["name"])
                if any(
                    a["label"] == digest and a["state"] == "uploaded"
                    and a["name"] != "larp-offline-" + (a.get("digest") or "").removeprefix("sha256:") + ".exe"
                    for a in existing.get(key, [])
                ):
                    continue
                result.append(dict(tag=tag, build=m[1], channel=channel, asset=asset["name"], digest=digest, key=key))
    return result


def identify(item):
    from pathlib import Path
    data = Path(item["asset"]).read_bytes()
    if "sha256:" + hashlib.sha256(data).hexdigest() != item["digest"]:
        raise ValueError("Official package digest mismatch")
    with zipfile.ZipFile(io.BytesIO(data)) as z:
        build = z.read("Larp/BUILD.txt").decode("utf-8-sig")
        runtime = hashlib.sha256(z.read("Larp/bin/larp.exe")).hexdigest()
    if not re.search(r"(?im)^larp\.exe SHA-256:\s*" + runtime + r"\s*$", build):
        raise ValueError("Runtime hash disagrees with BUILD.txt")
    identity_build = item["tag"]
    if not re.search(r"(?im)^Larp(?:City)?\s+" + re.escape(identity_build) + r"\s+.*Windows\s+" + item["channel"] + r"\b", build):
        raise ValueError("Unexpected build or GPU")
    commit = re.search(r"(?im)^Commit:\s*([a-f0-9]{40})\s*$", build)
    if not commit:
        raise ValueError("No source commit in BUILD.txt")
    return {"runtime": runtime, "commit": commit[1]}


if __name__ == "__main__":
    if sys.argv[1] == "discover":
        jobs = discover()
        outputs = {"matrix": json.dumps(jobs, separators=(",", ":")), "pending": str(bool(jobs)).lower()}
    else:
        outputs = identify(json.loads(os.environ["BUILD_ITEM"]))
    with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as out:
        for key, value in outputs.items():
            print(f"{key}={value}", file=out)
