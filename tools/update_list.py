"""Keeps payloads.json up to date: the programs that PS5 Hub's setup and Payload Manager can install.

Without arguments it looks for newer versions on GitHub. .github/workflows/tool-list.yml does that every day.
Before a release, "python tools/update_list.py v1.8.0 folder" enters this project's own programs from that folder.
"""
import hashlib
import json
import os
import re
import sys
import urllib.request
from datetime import date, datetime, timedelta, timezone
from pathlib import Path

LIST = Path(__file__).resolve().parents[1] / "payloads.json"
OWN = "Bueskyting/PS5-Hub"
# A new version waits this long, so that a broken or hijacked release gets noticed before this list passes it on.
WAIT = timedelta(days=3)
# Like "v1.50" or "1.17beta13b". Payload Manager and the hub tell programs apart by what comes before the version.
TAG = re.compile(r"v?\d[\w.-]{0,40}", re.ASCII)
UNFINISHED = re.compile(r"rc|alpha|preview", re.IGNORECASE)

# `file` is the program's name in a release, `as` its name on the PS5. Payload Manager tells programs apart by that name
# up to the version. `only` keeps a tool at a version that has been tried on a PS5.
TOOLS = [
    {"id": "nexhen", "name": "nexHEN", "repo": "ItsJokerZz/nexHEN", "file": r"nexHEN-PS5\.elf", "as": "nexHEN_v{}.elf",
     "category": "System & Homebrew", "about": "The homebrew enabler. Start it before the other tools. It also runs the file server (FTP) that PS5 Hub copies with."},
    {"id": "kstuff-14xx", "name": "kstuff for 14.00 to 14.42", "repo": "Fenix46/kstuff-ng-14.xx", "file": r"kstuff\.elf", "as": "kstuff.elf", "only": "v0.1.6",
     "category": "System & Homebrew", "about": "Only for system software 14.00 to 14.42. PS5 Hub's Setup puts it where nexHEN looks for it: /data/nexHEN/assets/services/kstuff.elf. Don't add it to autoload as well."},
    {"id": "shadowmountplus", "name": "ShadowMountPlus", "repo": "drakmor/ShadowMountPlus", "file": r"shadowmountplus\.elf", "as": "ShadowMountPlus_v{}.elf",
     "category": "Games", "about": "Shows homebrew apps and emulators from /data/homebrew on the home screen."},
    {"id": "ps5-web-file-manager", "name": "File Manager", "repo": "owendswang/ps5-web-file-manager", "file": r"web-file-mgr-v[\d.]+\.elf", "as": "ps5-web-file-manager_v{}.elf",
     "category": "Files & Saves", "about": "The PS5's files in a browser, on port 8888. PS5 Hub reads the free space from it."},
    {"id": "garlic-savemgr", "name": "Save Manager", "repo": "earthonion/garlic-savemgr", "file": r"garlic-savemgr\.elf", "as": "garlic-savemgr_v{}.elf",
     "category": "Files & Saves", "about": "Exports and imports saves in a browser, on port 8082."},
    {"id": "gta6-trainer", "name": "GTA 6 Trainer", "repo": OWN, "file": r"gta6-trainer\.elf", "as": "gta6-trainer.elf",
     "category": "Games", "about": "Single-player trainer for GTA 6 version 1.003.001. Start it once your save is loaded; every switch is off at first."},
    {"id": "controller-battery", "name": "Controller Battery", "repo": OWN, "file": r"controller-battery\.elf", "as": "controller-battery.elf",
     "category": "Utilities & Tools", "about": "Tells PS5 Hub how full the controllers are. PS5 Hub starts it by itself."},
]


def fetch(url):
    headers = {"User-Agent": "release-check"}
    if url.startswith("https://api.github.com/") and os.environ.get("GITHUB_TOKEN"):
        headers["Authorization"] = "Bearer " + os.environ["GITHUB_TOKEN"]
    with urllib.request.urlopen(urllib.request.Request(url, headers=headers), timeout=60) as answer:
        return answer.read()


def major(version):
    number = re.search(r"\d+", version)
    return int(number[0]) if number else 0


def checked(program, name):
    """The program's checksum. Only programs for the PS5 get into the list."""
    if program[:4] != b"\x7fELF":
        raise ValueError(f"{name} isn't a PS5 program")
    return hashlib.sha256(program).hexdigest()


def entry(tool, version, url, checksum, day):
    version = version.lstrip("v")
    return {"id": tool["id"], "name": tool["name"], "filename": tool["as"].format(version), "url": url, "description": tool["about"], "version": version,
            "last_update": day, "category": tool["category"], "checksum": checksum, "author": tool["repo"].split("/")[0],
            "source": f"https://github.com/{tool['repo']}/releases", "details_url": f"https://github.com/{tool['repo']}"}


def newest(tool, old):
    """The newest finished release that has the program. A late fix for an older line isn't news."""
    found, until = [], (datetime.now(timezone.utc) - WAIT).strftime("%Y-%m-%dT%H:%M:%SZ")
    for release in json.loads(fetch(f"https://api.github.com/repos/{tool['repo']}/releases?per_page=50")):
        tag, assets = release["tag_name"], [a for a in release["assets"] if re.fullmatch(tool["file"], a["name"])]
        if not assets or release["draft"] or release["prerelease"] or not TAG.fullmatch(tag) or UNFINISHED.search(tag):
            continue
        asset = assets[0]
        url, told = asset["browser_download_url"], (asset.get("digest") or "").removeprefix("sha256:")
        # Files can be exchanged after the release. GitHub's times sort like text.
        waited = tool["repo"] == OWN or max(release["published_at"], asset["updated_at"]) <= until
        listed = url == old.get("url") and told in ("", old.get("checksum"))
        if tag == tool["only"] if "only" in tool else (waited or listed) and major(tag) >= major(old.get("version", "")):
            found.append((major(tag), release["published_at"], tag, url, told))
    if not found:
        raise ValueError("no release has the program")
    _, day, tag, url, told = max(found)
    if told and url == old.get("url") and told == old.get("checksum"):
        return entry(tool, tag, url, told, day[:10])
    checksum = checked(fetch(url), url)
    if told and told != checksum:
        raise ValueError("the download doesn't match GitHub's checksum")
    return entry(tool, tag, url, checksum, day[:10])


def main(release=None, folder=None):
    old = {e["id"]: e for e in json.loads(LIST.read_text("utf-8"))["payloads"]} if LIST.exists() else {}
    new = []
    for tool in TOOLS:
        before = old.get(tool["id"], {})
        try:
            if release and tool["repo"] == OWN:
                checksum = checked((Path(folder) / tool["as"]).read_bytes(), tool["as"])
                now = entry(tool, release, f"https://github.com/{OWN}/releases/download/{release}/{tool['as']}", checksum, date.today().isoformat())
            else:
                now = newest(tool, before)
        except Exception as error:  # One tool that can't be read must not hold up the others.
            print(f"::warning::{tool['name']} stays as it is: {error}")
            now = before
        if now:
            new.append(now)
            if now != before:
                print(f"{tool['name']}: {before.get('version', 'new')} -> {now['version']}")
    LIST.write_text(json.dumps({"name": "PS5 Hub", "payloads": new}, indent=2, ensure_ascii=False) + "\n", "utf-8", newline="\n")


if __name__ == "__main__":
    main(*sys.argv[1:])
