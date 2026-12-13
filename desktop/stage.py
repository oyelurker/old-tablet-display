"""Stage the local Windows x64 preview after building the GUI and debug viewer."""
import argparse
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import tempfile
import urllib.request

ROOT = Path(__file__).resolve().parent
LOCK = ROOT / "adb.lock.json"
REPO = "https://repo.msys2.org/mingw/ucrt64/"


def verify(path, expected):
    if hashlib.sha256(path.read_bytes()).hexdigest() != expected:
        raise ValueError(f"SHA-256 mismatch for {path.name}")


def stage(cache, target):
    apk = ROOT.parent / "android/app/build/outputs/apk/debug/app-debug.apk"
    metadata = json.loads(apk.with_name("output-metadata.json").read_bytes())
    if (metadata["applicationId"] != "org.oldtabletdisplay.viewer"
            or metadata["elements"][0]["versionCode"] != 2
            or metadata["elements"][0]["outputFile"] != apk.name):
        raise ValueError("Build the regular version 2 debug viewer without -PdesignPreview")
    cache.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=cache) as temp:
        work = Path(temp)
        bundle = work / "adb"
        bundle.mkdir()
        for name, package in json.loads(LOCK.read_bytes()).items():
            archive = cache / name
            if not archive.exists():
                print("Downloading", name, flush=True)
                part = work / name
                urllib.request.urlretrieve(REPO + name, part)
                verify(part, package["sha256"])
                part.replace(archive)
            verify(archive, package["sha256"])
            subprocess.run(["tar.exe", "-xf", archive, "-C", work, *package["files"]], check=True)
            for member, digest in package["files"].items():
                path = work / member
                verify(path, digest)
                dest = bundle / (path.name if member.startswith("ucrt64/bin/")
                                 else member.removeprefix("ucrt64/share/"))
                dest.parent.mkdir(parents=True, exist_ok=True)
                shutil.copyfile(path, dest)
        shutil.copyfile(LOCK, bundle / LOCK.name)
        shutil.copytree(ROOT / "adb-notices", bundle / "adb-notices")
        shutil.copyfile(ROOT / "ADB-NOTICE.md", bundle / "NOTICE.md")
        target.mkdir(parents=True, exist_ok=True)
        shutil.copytree(bundle, target / "adb", dirs_exist_ok=True)
        shutil.copyfile(apk, target / "viewer.apk")
        print("Staged", target)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--profile", choices=["release", "debug"], default="release")
    args = parser.parse_args()
    stage(ROOT / "target/adb-cache", ROOT / "target" / args.profile / "tools")
