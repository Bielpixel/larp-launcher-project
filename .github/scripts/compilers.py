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

PORT_TAG = r"v(\d+)\.(\d+)(?:\.(\d+))?(?:-(?:amd|nvidia)(?:\.\d+)?)?(?:-rc\.\d+)?"
OFFLINE_V14_RELEASE = "v1.4-rc.1"
V14_PIPELINE_FILES = ("pipeline.rs", "pipeline/blobs.rs", "pipeline/make.rs", "pipeline/manifest.rs")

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
            m = re.fullmatch(PORT_TAG, tag)
            if release["draft"] or not m:
                continue
            version = tuple(int(part or 0) for part in m.groups())
            if version < (1, 3, 0):
                continue
            if version >= (1, 4, 0) and tag != OFFLINE_V14_RELEASE:
                print(f"::notice::{tag} ainda não tem adaptação offline verificada", file=sys.stderr)
                continue
            amd_tag = re.sub(r"^(v\d+\.\d+(?:\.\d+)?)(-rc\.\d+)?$", r"\1-amd\2", tag)
            for asset in release["assets"]:
                m = re.fullmatch(r"larp-(v.+)-windows(-amd|-nvidia)?-UPDATE\.zip", asset["name"])
                if not m or asset["state"] != "uploaded":
                    continue
                channel = "amd" if m[2] == "-amd" else "nvidia"
                build = m[1]
                if build != tag and not (channel == "amd" and build == amd_tag):
                    continue
                key = f"compiler-{channel}-{build if '-rc.' in build else tag}"
                aliases = {key, f"compiler-{channel}-{build}"}
                digest = asset.get("digest") or ""
                if not re.fullmatch("sha256:[a-f0-9]{64}", digest):
                    raise ValueError("Missing official SHA-256 for " + asset["name"])
                if any(
                    a["label"] == digest and a["state"] == "uploaded"
                    and re.fullmatch(r"larp-offline-[a-f0-9]{64}\.exe", a["name"])
                    and a["name"] != "larp-offline-" + (a.get("digest") or "").removeprefix("sha256:") + ".exe"
                    for alias in aliases for a in existing.get(alias, [])
                ):
                    continue
                result.append(dict(tag=tag, build=build, channel=channel, asset=asset["name"], digest=digest, key=key))
    return result


def identify(item):
    data = Path(item["asset"]).read_bytes()
    if "sha256:" + hashlib.sha256(data).hexdigest() != item["digest"]:
        raise ValueError("Official package digest mismatch")
    with zipfile.ZipFile(io.BytesIO(data)) as z:
        build = z.read("Larp/BUILD.txt").decode("utf-8-sig")
        exe = z.read("Larp/bin/larp.exe")
        runtime = hashlib.sha256(exe).hexdigest()
    if not re.search(r"(?im)^larp\.exe SHA-256:\s*" + runtime + r"\s*$", build):
        raise ValueError("Runtime hash disagrees with BUILD.txt")
    identity = re.search(r"(?im)^Larp(?:City)?[ \t]+(v\S+)[ \t]+-[ \t]+Windows[ \t]+(AMD|NVIDIA)\b", build)
    allowed_tags = {item["build"]}
    if "-rc." not in item["tag"]:
        allowed_tags.add(item["tag"])
    if not identity or identity[1] not in allowed_tags or identity[2].lower() != item["channel"]:
        raise ValueError("Unexpected build or GPU")
    commit = re.search(r"(?im)^Commit:\s*([a-f0-9]{40})\s*$", build)
    if not commit:
        raise ValueError("No source commit in BUILD.txt")
    result = {"runtime": runtime, "commit": commit[1]}
    if item["tag"] == OFFLINE_V14_RELEASE:
        # Read the production manifest configuration, excluding the literals
        # in upstream test examples. The ZIP and executable were both verified above.
        flags = set(re.findall(
            rb"features=;target=x86_64-pc-windows-msvc;profile=release;opt-level=3;"
            rb"target-features=cmpxchg16b,fxsr,sse,sse2,sse3;rustflags=[a-f0-9]{32}", exe,
        ))
        rustc = set(re.findall(
            rb"rustc [0-9.]+ \([a-f0-9]+ [0-9-]+\) \| binary: rustc \| commit-hash: [a-f0-9]{40}"
            rb" \| commit-date: [0-9-]+ \| host: x86_64-pc-windows-msvc \| release: [0-9.]+"
            rb" \| LLVM version: [0-9.]+", exe,
        ))
        if len(flags) != 1 or len(rustc) != 1:
            raise ValueError("Could not identify the official pipeline build configuration")
        result.update(build_config=flags.pop().decode("ascii"), rustc=rustc.pop().decode("ascii"))
    return result


def snapshot_pipeline_sources(upstream, destination):
    for relative in V14_PIPELINE_FILES:
        path = destination / relative
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(subprocess.check_output(
            ["git", "-C", str(upstream), "show", f"HEAD:crates/larp-gpu/src/{relative}"],
        ))


if __name__ == "__main__":
    if sys.argv[1] == "snapshot-pipeline-sources":
        snapshot_pipeline_sources(Path(sys.argv[2]), Path(sys.argv[3]))
        sys.exit(0)
    if sys.argv[1] == "discover":
        jobs = discover()
        outputs = {"matrix": json.dumps(jobs, separators=(",", ":")), "pending": str(bool(jobs)).lower()}
    else:
        outputs = identify(json.loads(os.environ["BUILD_ITEM"]))
    with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as out:
        for key, value in outputs.items():
            print(f"{key}={value}", file=out)
