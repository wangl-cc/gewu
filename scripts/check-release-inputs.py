"""Check the source files shared by the desktop packaging jobs, without building Gewu."""

import configparser
import json
import plistlib
from pathlib import Path

from PIL import Image


def require(condition, message):
    if not condition:
        raise SystemExit(message)


def check_image(path, kind, dimensions):
    with Image.open(path) as image:
        require(image.format == kind and image.size == dimensions, f"Unexpected image format or size in {path}")
        image.verify()


def check_linux(app_id):
    entry = configparser.ConfigParser(interpolation=None)
    entry.read(Path("assets/linux") / f"{app_id}.desktop")
    app = entry["Desktop Entry"]
    require(app["Icon"] == app["StartupWMClass"] == app_id, "Desktop application ID mismatch")
    require(app["Exec"] == "gewu %F", "Desktop command must open files with the packaged executable")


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
    check_linux("cc.loongw.Gewu")
    check_macos("cc.loongw.Gewu")
    for appearance in ["dark", "light"]:
        check_image(Path(f"assets/icon-{appearance}.png"), "PNG", (512, 512))
    check_image(Path("assets/windows/Gewu.ico"), "ICO", (256, 256))
