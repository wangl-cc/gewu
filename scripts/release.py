"""Publish one build per channel. GitHub stores packages and Cloudflare serves the signed feeds."""

import base64
import hashlib
import json
import os
import re
import shlex
import subprocess
import sys
import time
import urllib.error
import urllib.request
from dataclasses import dataclass
from datetime import datetime
from pathlib import Path

from cryptography.exceptions import InvalidSignature
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey, Ed25519PublicKey

CHANNELS = ("stable", "nightly")
PACKAGES = {
    "macos-arm64": "zip",
    "macos-x86_64": "zip",
    "windows-x86_64": "zip",
    "linux-x86_64": "tar.gz",
    "linux-aarch64": "tar.gz",
}
DIST = Path("dist")
SITE = Path("site")


def require(condition, message):
    if not condition:
        raise SystemExit(message)


def encode(data):
    return base64.b64encode(data).decode("ascii")


def decode(data):
    return base64.b64decode(data, validate=True)


def public_keys(channel):
    return [Ed25519PublicKey.from_public_bytes(decode(key))
            for key in os.environ[f"{channel.upper()}_UPDATE_KEYS"].split(",")]


def tag(channel, version):
    return "nightly" if channel == "nightly" else f"v{version}"


def filename(version, platform):
    return f"Gewu-v{version}-{platform}.{PACKAGES[platform]}"


def url(channel, version, platform):
    return (f"https://github.com/{os.environ['GH_REPO']}/releases/download/"
            f"{tag(channel, version)}/{filename(version, platform)}")


def sign():
    key = Ed25519PrivateKey.from_private_bytes(decode(os.environ["UPDATE_SIGNING_KEY"]))
    channel = os.environ["GEWU_CHANNEL"]
    version = os.environ["GEWU_VERSION"]
    feed = {"schema": 1, "artifacts": {}}
    for platform in PACKAGES:
        path = DIST / filename(version, platform)
        system, arch = platform.split("-")
        with path.open("rb") as file:
            digest = hashlib.file_digest(file, "sha256").hexdigest()
        payload = json.dumps(dict(
            version=version, build=int(os.environ["GEWU_BUILD"]), commit=os.environ["GITHUB_SHA"],
            channel=channel, os=system, arch=arch, minimum_os="15.0.0" if system == "macos" else None,
            url=url(channel, version, platform), size=path.stat().st_size, sha256=digest,
        ), separators=(",", ":")).encode()
        feed["artifacts"][platform] = dict(payload=encode(payload), signature=encode(key.sign(payload)))
    verify(channel, feed)
    (DIST / f"Gewu-v{version}.json").write_text(json.dumps(feed) + "\n")


def verify(channel, feed):
    """Verify raw payloads, including the associations used to render the installer."""
    keys = public_keys(channel)
    require(feed["schema"] == 1 and feed["artifacts"].keys() == PACKAGES.keys(), "Incomplete feed")
    records = {}
    identities = set()
    for platform, signed in feed["artifacts"].items():
        payload = decode(signed["payload"])
        for public in keys:
            try:
                public.verify(decode(signed["signature"]), payload)
                break
            except InvalidSignature:
                continue
        else:
            raise SystemExit(f"Invalid signature for {channel} {platform}")
        record = json.loads(payload)
        version = record["version"]
        suffix = r"-nightly-[0-9]{14}" if channel == "nightly" else ""
        require(re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+" + suffix, version)
                and record["channel"] == channel and f"{record['os']}-{record['arch']}" == platform
                and record["url"] == url(channel, version, platform)
                and 0 < record["size"] <= 512 * 1024 * 1024 and record["build"] > 0
                and re.fullmatch(r"[0-9a-f]{64}", record["sha256"]), f"Invalid record for {platform}")
        identities.add((version, record["build"], record["commit"]))
        records[platform] = record
    require(len(identities) == 1, "Packages belong to different builds")
    return records


def gh(*args):
    return subprocess.check_output(["gh", *args], text=True).strip()


def api(path, *args):
    return json.loads(gh("api", f"repos/{os.environ['GH_REPO']}/{path}", *args))


@dataclass
class Published:
    feed: dict
    records: dict
    complete: bool

    @property
    def identity(self):
        return next(iter(self.records.values()))


def releases():
    return [r for page in api("releases?per_page=100", "--paginate", "--slurp") for r in page]


def published(channel):
    candidates = [r for r in releases() if not r["draft"] and (
        r["tag_name"] == "nightly" if channel == "nightly" else not r["prerelease"])]
    if not candidates:
        return None
    release = max(candidates, key=lambda r: r["published_at"])
    assets = {a["name"]: a for a in release["assets"] if a["state"] == "uploaded"}
    # Publish the record last. An interrupted package upload leaves the previous one live.
    manifests = [name for name in assets if name.startswith("Gewu-v") and name.endswith(".json")]
    require(manifests, f"Missing signed record for {channel}")
    name = max(manifests, key=lambda n: assets[n]["id"])
    data = gh("release", "download", release["tag_name"], "--pattern", name, "--output", "-")
    feed = json.loads(data)
    records = verify(channel, feed)
    version = next(iter(records.values()))["version"]
    require(release["tag_name"] == tag(channel, version) and name == f"Gewu-v{version}.json",
            "Release tag and record disagree")
    complete = all((asset := assets.get(filename(version, platform)))
                   and asset["size"] == record["size"] and asset["digest"] == "sha256:" + record["sha256"]
                   for platform, record in records.items())
    return Published(feed, records, complete)


def nightly_ref():
    return next((ref["object"]["sha"] for ref in api("git/matching-refs/tags/nightly")
                 if ref["ref"] == "refs/tags/nightly"), None)


def finalize_nightly(info):
    sha = info["commit"]
    if nightly_ref() != sha:
        gh("api", "--method", "PATCH", f"repos/{os.environ['GH_REPO']}/git/refs/tags/nightly",
           "-f", f"sha={sha}", "-F", "force=true")
    gh("release", "edit", "nightly", "--target", sha, "--latest=false", "--prerelease",
       "--title", f"Gewu v{info['version']}", "--notes", f"Built from {sha}.")


def site_files(feeds):
    """Public bytes shared by the skip decision, deployment and verification."""
    files = {}
    cases = []
    for channel, batch in feeds.items():
        if batch is None:
            continue
        require(batch.complete, f"Incomplete {channel} packages")
        files[f"{channel}.json"] = (json.dumps(batch.feed) + "\n").encode()
        for platform, record in batch.records.items():
            if platform.startswith(("macos-", "linux-")):
                cases.append(f"    {channel}:{platform}) url={shlex.quote(record['url'])}; sha256={record['sha256']} ;;")
    template = Path("distribution/install.sh.in").read_text()
    require(template.count("    # GEWU_ARTIFACTS") == 1, "Missing installer template slot")
    files["install.sh"] = template.replace("    # GEWU_ARTIFACTS", "\n".join(cases)).encode()
    return files


def served(name, expected):
    # Cloudflare rejects urllib's default user agent on the update host.
    request = urllib.request.Request(f"{os.environ['GEWU_UPDATE_BASE']}/{name}",
                                     headers={"User-Agent": "Gewu-Release/1.0"})
    try:
        with urllib.request.urlopen(request, timeout=15) as response:
            if response.read(len(expected) + 1) == expected:
                return True
        print(f"{name} differs from the release", file=sys.stderr)
    except (urllib.error.URLError, TimeoutError) as error:
        print(f"Cannot read {name}: {error}", file=sys.stderr)
    return False


def site_matches(files):
    require("install.sh" in files and f"{os.environ['GEWU_CHANNEL']}.json" in files, "Incomplete update site")
    return all(served(name, data) for name, data in files.items())


def confirm():
    # Verify the exact payload staged for this deployment before retiring older Nightlies.
    files = {path.name: path.read_bytes() for path in SITE.iterdir() if path.name != "_headers"}
    for delay in (0, 5, 15, 30):
        time.sleep(delay)
        if site_matches(files):
            break
    else:
        raise SystemExit("Published site does not match the release")
    if os.environ["GEWU_CHANNEL"] != "nightly":
        return
    release = api("releases/tags/nightly")
    pattern = r"Gewu-v([0-9]+\.[0-9]+\.[0-9]+-nightly-[0-9]{14})\.json"
    versions = [m[1] for asset in sorted(release["assets"], key=lambda a: -a["id"])
                if (m := re.fullmatch(pattern, asset["name"]))]
    for version in versions[2:]:
        names = [f"Gewu-v{version}.json", *(filename(version, p) for p in PACKAGES)]
        for asset in release["assets"]:
            if asset["name"] in names:
                gh("release", "delete-asset", "nightly", asset["name"], "--yes")


def matrix(target):
    runners = {
        "macos-arm64": "xcode-27",
        "macos-x86_64": "macos-26-intel",
        "windows-x86_64": "windows-latest",
        "linux-x86_64": "ubuntu-24.04",
        "linux-aarch64": "ubuntu-24.04-arm",
    }
    platforms = {
        "nightly": list(PACKAGES), "macos-signed": ["macos-arm64", "macos-x86_64"],
        "windows-x64": ["windows-x86_64"],
    }.get(target, [target])
    return [{"platform": p, "runner": runners[p], "ext": PACKAGES[p]} for p in platforms]


def prepare():
    channel = os.environ["GEWU_CHANNEL"]
    publishing = os.environ["PUBLISH"] == "true"
    version = subprocess.check_output(["scripts/app-version.sh"], text=True).strip()
    require(re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+", version), "Expected workspace version X.Y.Z")
    # created_at is preserved by a workflow rerun, unlike the runner's clock.
    run = api(f"actions/runs/{os.environ['GITHUB_RUN_ID']}")
    created = datetime.fromisoformat(run["created_at"].replace("Z", "+00:00"))
    build = int(created.timestamp())
    if channel == "nightly":
        version += created.strftime("-nightly-%Y%m%d%H%M%S")
        if publishing:
            require(os.environ["TARGET"] == "nightly" and os.environ["GITHUB_REF"] ==
                    "refs/heads/" + os.environ["DEFAULT_BRANCH"], "Publish the default branch only")
    elif publishing:
        require(os.environ["GITHUB_REF"] == f"refs/tags/v{version}", "Tag does not match workspace version")
    action = "build"
    if publishing:
        require(re.fullmatch(r"https://[a-zA-Z0-9.-]+", os.environ["GEWU_UPDATE_BASE"]), "Set GEWU_UPDATE_BASE")
        public_keys(channel)
        stable = os.environ.get("STABLE_UPDATE_KEYS", "")
        nightly = os.environ.get("NIGHTLY_UPDATE_KEYS", "")
        require(not set(stable.split(",")).intersection(nightly.split(",")), "Use distinct signing keys")
        previous = published(channel)
        if previous:
            old = previous.identity
            same = old["commit"] == os.environ["GITHUB_SHA"]
            if previous.complete and same and (channel == "nightly" or old["version"] == version):
                ready = channel != "nightly" or nightly_ref() == old["commit"]
                feeds = {name: previous if name == channel else published(name) for name in CHANNELS}
                action = "skip" if ready and site_matches(site_files(feeds)) else "deploy"
            else:
                def order(v):
                    return tuple(map(int, v.split("-")[0].split("."))), v
                require(build > old["build"] and order(version) > order(old["version"]),
                        "Release version and build must advance")
    print("keys=" + os.environ.get(f"{channel.upper()}_UPDATE_KEYS", ""))
    print("matrix=" + json.dumps(matrix(os.environ["TARGET"])))
    print(f"version={version}\nbuild={build}\naction={action}")


def publish():
    channel = os.environ["GEWU_CHANNEL"]
    version = os.environ["GEWU_VERSION"]
    ref = tag(channel, version)
    sha = os.environ["GITHUB_SHA"]
    if channel == "nightly":
        require(api("commits/" + os.environ["DEFAULT_BRANCH"])["sha"] == sha, "Stale nightly")
    previous = published(channel)
    if previous:
        old = previous.identity
        if previous.complete and old["commit"] == sha and old["version"] == version:
            return
        require(old["build"] < int(os.environ["GEWU_BUILD"]), "Cannot replace a newer release")
    record = DIST / f"Gewu-v{version}.json"
    verify(channel, json.loads(record.read_text()))
    existing = next((r for r in releases() if r["tag_name"] == ref), None)
    if not existing:
        flags = ["--prerelease", "--target", sha] if channel == "nightly" else ["--verify-tag"]
        gh("release", "create", ref, "--draft", "--title", ref, "--generate-notes", *flags)
    else:
        require(existing["draft"] or (channel == "nightly" and existing["prerelease"]),
                "Cannot replace a published stable release")
    packages = [str(DIST / filename(version, platform)) for platform in PACKAGES]
    gh("release", "upload", ref, "--clobber", *packages)
    gh("release", "upload", ref, "--clobber", str(record))
    if not existing or existing["draft"]:
        gh("release", "edit", ref, "--draft=false", *(["--latest=false"] if channel == "nightly" else []))


def prepare_site():
    channel = os.environ["GEWU_CHANNEL"]
    feeds = {name: published(name) for name in CHANNELS}
    current = feeds[channel]
    require(current and current.complete and current.identity["commit"] == os.environ["GITHUB_SHA"],
            "The published packages are incomplete or superseded")
    if channel == "nightly":
        finalize_nightly(current.identity)
    SITE.mkdir(exist_ok=True)
    for name, data in site_files(feeds).items():
        (SITE / name).write_bytes(data)
    (SITE / "_headers").write_text("/*\n  Cache-Control: no-cache\n")


if __name__ == "__main__":
    {"prepare": prepare, "sign": sign, "publish": publish, "site": prepare_site, "confirm": confirm}[sys.argv[1]]()
