"""Check the final candidate without executing anything in the archives."""
from hashlib import sha256
import json
import re
from pathlib import Path
import tomllib
from zipfile import ZipFile

ROOT = Path(__file__).resolve().parents[2]
version = tomllib.loads((ROOT / "desktop/Cargo.toml").read_text())["package"]["version"]
assets = ROOT / "desktop/target/dist" / version
stem = "old-tablet-display-" + version
lock = json.loads((ROOT / "desktop/viewer.lock.json").read_bytes())
apk = "viewer-" + lock["versionName"] + ".apk"


def require(value, message):
    if not value:
        raise ValueError(message)


def digest(data):
    return sha256(data).hexdigest()


def check_paths(data, name):
    # Rust panics and other diagnostics may include the absolute source location.
    for prefix in (rb"[a-z]:[\\/]users[\\/]", rb"/(?:home|users)/"):
        if re.search(prefix, data, re.I) or re.search(prefix, data.replace(b"\0", b""), re.I):
            raise ValueError(f"Local profile path in {name}. Rebuild with packaging/windows/build.ps1")


def check():
    host = tomllib.loads((ROOT / "host/Cargo.toml").read_text())["package"]["version"]
    require(host == version, "Host and desktop versions differ")
    notes = (assets / "RELEASE.md").read_text(encoding="utf8")
    require(notes == (ROOT / "packaging/windows/RELEASE.md").read_text(encoding="utf8"),
            "Release notes differ from source")
    require(notes.startswith(f"# Old Tablet Display {version}\n"), "Stale release version")
    require(f"Viewer {lock['versionName']} " in notes and lock["certificateSha256"] in notes,
            "Release notes do not match viewer identity")
    source = json.loads((ROOT / "desktop/adb-source.lock.json").read_bytes())
    require(source["package"] in json.loads((ROOT / "desktop/adb.lock.json").read_bytes()),
            "ADB source lock mismatch")
    require(digest((assets / source["archive"]).read_bytes()) == source["sha256"],
            "Incorrect ADB source archive")
    notices = (assets / "THIRD-PARTY.txt").read_text(encoding="utf8")
    require(source["archive"] in notices and source["sha256"] in notices,
            "Source instructions do not match the ADB source lock")
    for name in ("libusb-NOTICE.txt", "lz4-LICENSE.txt", "usb.txt"):
        text = (ROOT / "desktop/adb-notices" / name).read_text(encoding="utf8")
        require(text.strip() and text in notices, f"Missing third-party notice: {name}")
    names = {source["archive"], apk, "viewer.lock.json", "THIRD-PARTY.txt", "RELEASE.md",
             stem + "-setup.exe", stem + "-cli.zip", stem + "-portable.zip"}
    require({p.name for p in assets.iterdir()} == names | {"SHA256SUMS"}, "Unexpected assets")
    lines = (assets / "SHA256SUMS").read_text().splitlines()
    require(lines == [digest((assets / n).read_bytes()) + "  " + n for n in sorted(names)], "Bad checksums")
    require(digest((assets / apk).read_bytes()) == lock["sha256"], "Wrong viewer")
    require(json.loads((assets / "viewer.lock.json").read_bytes()) == lock, "Wrong viewer metadata")
    expected = {"tools/viewer.apk": lock["sha256"],
                "THIRD-PARTY.txt": digest((assets / "THIRD-PARTY.txt").read_bytes())}
    for folder, source in [("desktop/adb-notices", "tools/adb/adb-notices"), ("docs/guide", "guide")]:
        for p in (ROOT / folder).rglob("*"):
            if p.is_file():
                expected[source + "/" + p.relative_to(ROOT / folder).as_posix()] = digest(p.read_bytes())
    for path, name in [("desktop/adb.lock.json", "tools/adb/adb.lock.json"),
                       ("desktop/ADB-NOTICE.md", "tools/adb/NOTICE.md"),
                       ("packaging/windows/QUICKSTART.md", "QUICKSTART.md"), ("LICENSE", "LICENSE")]:
        expected[name] = digest((ROOT / path).read_bytes())
    for package in json.loads((ROOT / "desktop/adb.lock.json").read_bytes()).values():
        for name, checksum in package["files"].items():
            rel = Path(name).name if name.startswith("ucrt64/bin/") else name.removeprefix("ucrt64/share/")
            expected["tools/adb/" + rel] = checksum
    for flavor, project, exe in [("cli", "host", "old-tablet-display.exe"),
                                 ("portable", "desktop", "tablet-display-desktop.exe")]:
        binary = (ROOT / project / "target/release" / exe).read_bytes()
        check_paths(binary, exe)
        files = expected | {exe: digest(binary)}
        with ZipFile(assets / f"{stem}-{flavor}.zip") as archive:
            members = [i for i in archive.infolist() if not i.is_dir()]
            require(len(members) == len(files), "Unexpected file count")
            require({i.filename: digest(archive.read(i)) for i in members} == files, "Archive mismatch")
        print(flavor, len(files), "files verified")
    print("All candidate checksums match")


if __name__ == "__main__":
    check()
