"""Build local release candidates from locked Windows binaries and a pinned viewer."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import tomllib
import urllib.request

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
TARGET = ROOT / "desktop/target"
sys.path.insert(0, str(ROOT / "desktop"))
sys.dont_write_bytecode = True
import stage

NSIS = "https://github.com/electron-userland/electron-builder-binaries/releases/download/nsis-3.0.4.1/nsis-3.0.4.1.7z"
SHA = "9877df902530f96357d13a7a31ae2b9df67f48b11ffc9a1700a7c961574ec5fa"
VERSION = tomllib.loads((ROOT / "desktop/Cargo.toml").read_text())["package"]["version"]


def compiler(work):
    archive = TARGET / "nsis.7z"
    if not archive.exists():
        urllib.request.urlretrieve(NSIS, archive)
    stage.verify(archive, SHA)
    nsis = work / "nsis"
    nsis.mkdir()
    subprocess.run(["tar.exe", "-xf", archive, "-C", nsis], check=True)
    return nsis / "Bin/makensis.exe"


def adb_source(work, out):
    lock = json.loads((ROOT / "desktop/adb-source.lock.json").read_bytes())
    if lock["package"] not in json.loads(stage.LOCK.read_bytes()):
        raise ValueError("ADB source lock does not match the Windows package")
    name = lock["archive"]
    cache = TARGET / "adb-cache" / name
    if not cache.exists():
        part = work / name
        urllib.request.urlretrieve("https://repo.msys2.org/mingw/sources/" + name, part)
        stage.verify(part, lock["sha256"])
        part.replace(cache)
    stage.verify(cache, lock["sha256"])
    shutil.copyfile(cache, out / name)


def notices(output):
    packages = {}
    for crate in ("host", "desktop"):
        meta = subprocess.check_output(["cargo", "metadata", "--locked", "--format-version", "1",
                                        "--filter-platform", "x86_64-pc-windows-msvc"], cwd=ROOT / crate)
        for dep in json.loads(meta)["packages"]:
            if dep["name"] in {"openh264", "openh264-sys2"}:
                raise ValueError("Review codec redistribution before bundling OpenH264")
            if dep["source"]:
                packages[dep["name"], dep["version"]] = dep
    with output.open("w", encoding="utf8") as notice:
        print((HERE / "DISTRIBUTION.md").read_text(encoding="utf8"), file=notice)
        for path in [ROOT / "desktop/ADB-NOTICE.md", *sorted((ROOT / "desktop/adb-notices").glob("*.txt"))]:
            print(f"\n---\n{path.name}", file=notice)
            print(path.read_text(encoding="utf8"), file=notice)
        for (name, version), dep in sorted(packages.items()):
            folder = Path(dep["manifest_path"]).parent
            print(f"\n---\n{name} {version} | {dep['license']} | https://crates.io/crates/{name}/{version}", file=notice)
            files = {p for p in folder.iterdir() if p.is_file() and
                     p.name.upper().startswith(("LICENSE", "COPYING", "NOTICE", "UNLICENSE"))}
            if dep["license_file"]:
                files.add(folder / dep["license_file"])
            if name == "epaint_default_fonts":
                files.update((folder / "fonts").glob("*.txt"))
            if not files or name == "epaint_default_fonts":
                repo = (dep["repository"] or "").removeprefix("https://github.com/").split("/")
                if len(repo) > 1:
                    extra = HERE / "licenses" / (repo[1].removesuffix(".git") + ".txt")
                    if extra.is_file():
                        files.add(extra)
            if not files:
                raise ValueError(f"Review missing license for {name} {version}")
            for path in sorted(files):
                print(path.read_text(encoding="utf8", errors="replace"), file=notice)


def installer(work, payload, test, version):
    shutil.copy(HERE / "setup.nsi", work)
    shutil.copy(ROOT / "assets/windows/app.ico", work)
    with (work / "remove.nsh").open("w") as remove, (work / "check.nsh").open("w") as check:
        for path in sorted(payload.rglob("*"), reverse=True):
            rel = str(path.relative_to(payload))
            if any(c in rel for c in '$"\n'):
                raise ValueError(rel)
            target = f'"$INSTDIR\\{rel}"'
            if path.is_dir():
                print("RMDir", target, file=remove)
            else:
                print("Delete", target, file=remove)
                # Fail before modifying an installed payload if a file is locked.
                print(f"IfFileExists {target} 0 +5\nClearErrors\nFileOpen $2 {target} a\nIfErrors busy\nFileClose $2", file=check)
    cmd = [compiler(work), "/V2", "/DVERSION=" + version]
    if test:
        cmd.append("/DTEST_BUILD")
    subprocess.run([*cmd, "setup.nsi"], cwd=work, check=True)


def write_checksums(out):
    files = sorted(p.name for p in out.iterdir() if p.name != "SHA256SUMS")
    with (out / "SHA256SUMS").open("w", encoding="ascii", newline="\n") as sums:
        for name in files:
            print(hashlib.sha256((out / name).read_bytes()).hexdigest(), name, sep="  ", file=sums)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--viewer", type=Path)
    parser.add_argument("--test", action="store_true", help="separate installer smoke-test identity")
    parser.add_argument("--previous-test", action="store_true", help="older version label for upgrade fixture")
    args = parser.parse_args()
    if args.previous_test and not args.test:
        parser.error("--previous-test requires --test")
    version = "1.0.0-rc.0" if args.previous_test else VERSION
    apk, lock = stage.signed_viewer(args.viewer)
    dest = TARGET / ("packaging-test" if args.test else "dist") / version
    dest.parent.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=TARGET) as tmp:
        work = Path(tmp)
        out = work / "assets"
        out.mkdir()
        payload = work / "payload"
        payload.mkdir()
        stage.stage(TARGET / "adb-cache", payload / "tools", apk)
        shutil.copy(ROOT / "LICENSE", payload)
        shutil.copy(HERE / "QUICKSTART.md", payload)
        (payload / "guide").mkdir()
        for screen in ("display.png", "settings.png", "tablet.png"):
            shutil.copy(ROOT / "docs/guide" / screen, payload / "guide")
        notices(out / "THIRD-PARTY.txt")
        shutil.copy(out / "THIRD-PARTY.txt", payload)
        stem = "old-tablet-display-" + version
        gui = "tablet-display-desktop.exe"
        shutil.copy(TARGET / "release" / gui, payload)
        installer(work, payload, args.test, version)
        shutil.copy(work / "candidate.exe", out / (stem + "-setup.exe"))
        if not args.test:
            adb_source(work, out)
            shutil.make_archive(str(out / (stem + "-portable")), "zip", payload)
            (payload / gui).unlink()
            shutil.copy(ROOT / "host/target/release/old-tablet-display.exe", payload)
            shutil.make_archive(str(out / (stem + "-cli")), "zip", payload)
            shutil.copy(apk, out / ("viewer-" + lock["versionName"] + ".apk"))
            shutil.copy(ROOT / "desktop/viewer.lock.json", out)
            shutil.copy(HERE / "RELEASE.md", out)
            write_checksums(out)
        dest.mkdir(exist_ok=True)
        if set(p.name for p in dest.iterdir()) - set(p.name for p in out.iterdir()):
            raise ValueError("Unexpected existing release assets. Use a fresh output directory.")
        for asset in out.iterdir():
            os.replace(asset, dest / asset.name)
        print(dest)


if __name__ == "__main__":
    main()
