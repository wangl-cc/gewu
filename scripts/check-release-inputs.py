"""Check the source files shared by the desktop packaging jobs, without building Gewu."""

import configparser
import json
import plistlib
import xml.etree.ElementTree as ET
from pathlib import Path

import yaml
from PIL import Image


def require(condition, message):
    if not condition:
        raise SystemExit(message)


def check_image(path, kind, dimensions):
    with Image.open(path) as image:
        require(image.format == kind and image.size == dimensions, f"Unexpected image format or size in {path}")
        image.verify()


def check_flatpak(app_id):
    folder = Path("flatpak")
    manifest = yaml.safe_load((folder / f"{app_id}.yml").read_text())
    require(manifest["id"] == app_id, "Flatpak application ID mismatch")
    module = next(module for module in manifest["modules"] if module["name"] == "gewu")
    sources = {source["path"]: source["type"] for source in module["sources"]}
    # The release job generates both of these after vendoring the locked dependencies.
    generated = {"../build/flatpak/config.toml", "../build/flatpak/vendor"}
    for path, kind in sources.items():
        if path not in generated:
            source = folder / path
            require((kind == "file" and source.is_file()) or (kind == "dir" and source.is_dir()),
                    f"Missing or incorrect Flatpak source {path}")
    for directory in ("assets/icons", "assets/licenses"):
        require(any(s.get("dest") == directory and s["path"] == f"../{directory}" for s in module["sources"]),
                f"Flatpak must preserve {directory}")

    desktop = f"{app_id}.desktop"
    metainfo = f"{app_id}.metainfo.xml"
    for path in [desktop, metainfo, "../assets/icon-light.png"]:
        require(sources.get(path) == "file", f"Missing Flatpak asset {path}")
    entry = configparser.ConfigParser(interpolation=None)
    entry.read(folder / desktop)
    app = entry["Desktop Entry"]
    require(app["Icon"] == app["StartupWMClass"] == app_id, "Desktop application ID mismatch")
    metadata = ET.parse(folder / metainfo)
    require(metadata.findtext("id") == app_id and metadata.findtext("launchable") == desktop,
            "AppStream desktop ID mismatch")
    require(manifest["command"] == app["Exec"].split()[0] == metadata.findtext("provides/binary"),
            "Flatpak, desktop and AppStream executables differ")


def check_macos(app_id):
    folder = Path("assets/macos")
    with (folder / "Info.plist").open("rb") as file:
        info = plistlib.load(file)
    require(info["CFBundleIdentifier"] == app_id and info["CFBundleExecutable"] == "Gewu",
            "Unexpected macOS application identifier or executable")
    for key in ["CFBundleVersion", "CFBundleShortVersionString", "LSMinimumSystemVersion"]:
        require(isinstance(info[key], str), f"Invalid Info.plist key {key}")

    icon = folder / "Gewu.icon"
    artwork = json.loads((icon / "icon.json").read_text())
    images = [image["value"] for group in artwork["groups"] for layer in group["layers"]
              for image in layer["image-name-specializations"]]
    require(images, "Missing macOS icon artwork")
    for name in images:
        check_image(icon / "Assets" / name, "PNG", (1024, 1024))


if __name__ == "__main__":
    for name in ("lucide", "webpki-roots"):
        require((Path("assets/licenses") / f"{name}.txt").read_text().strip(), f"Empty {name} license")
    check_flatpak("cc.loongw.Gewu")
    check_macos("cc.loongw.Gewu")
    for appearance in ["dark", "light"]:
        check_image(Path(f"assets/icon-{appearance}.png"), "PNG", (512, 512))
    check_image(Path("assets/windows/Gewu.ico"), "ICO", (256, 256))
