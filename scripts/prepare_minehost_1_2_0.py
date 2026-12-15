#!/usr/bin/env python3
"""Prepare a verified replacement latest.json for the MineHost v1.2.0 draft.
Read-only on GitHub. Requires Python 3, authenticated gh, and minisign.
Run with no arguments to produce ./minehost-v1.2.0-repair/latest.json.
"""
import argparse
import base64
import binascii
import hashlib
import json
from pathlib import Path
import re
import shutil
import subprocess
import tempfile
from urllib.parse import quote, unquote, urlsplit

REPO = "sowhoia/minehost"
RELEASE_ID = 471023499
TAG = "v1.2.0"
VERSION = TAG[1:]
COMMIT = "5b80387135baee2ee44428d6896c9de69137efdc"
# Public updater signing key from app/src-tauri/tauri.conf.json at v1.2.0.
PUBLIC_KEY = ("dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IEM1"
              "MkEzQUJBMDc4MTVFODEKUldTQlhvRUh1am9xeGNBYkFEOUlXQjZ5VnJS"
              "L0VEdERrNzJEdU1rSllNcnpabUFWU0lBOUdwYjgK")
PREFIX = f"/{REPO}/releases/"
PUBLIC_URL = f"https://github.com{PREFIX}download/{TAG}/"
DRAFT_TAG = "untagged-f9b481442479325e9865"
SOURCE_PATHS = {f"{PREFIX}download/{TAG}", f"{PREFIX}download/{DRAFT_TAG}",
                f"{PREFIX}latest/download"}
RENAMED = re.compile(r"^MineHost_(?:windows|macos-AppleSilicon|linux)([-_].+)$")
VALID_FILENAME = re.compile(r"^MineHost[A-Za-z0-9._-]+$")
FAMILIES = {"linux-x86_64", "windows-x86_64", "darwin-aarch64"}


def require(ok, message):
    if not ok:
        raise ValueError(message)


def gh_api(endpoint, *extra):
    return subprocess.check_output(
        ["gh", "api", "--hostname", "github.com", "--method", "GET", *extra, endpoint],
        timeout=180,
    )


def asset_catalog(release):
    require(release.get("id") == RELEASE_ID and release.get("tag_name") == TAG
            and release.get("target_commitish") == COMMIT
            and release.get("draft") is True and release.get("published_at") is None,
            "Unexpected release state: not the original unpublished draft.")
    assets = {}
    for asset in release["assets"]:
        name = asset["name"]
        require(name not in assets, f"Duplicate asset: {name}")
        if asset["state"] == "uploaded":
            assets[name] = asset
    return assets


def read_asset(asset, path):
    content = gh_api(f"repos/{REPO}/releases/assets/{int(asset['id'])}",
                     "-H", "Accept: application/octet-stream")
    require(len(content) == asset["size"], f"Size mismatch: {asset['name']}")
    expected = asset.get("digest")
    require(expected == "sha256:" + hashlib.sha256(content).hexdigest(),
            f"Missing or incorrect GitHub SHA-256: {asset['name']}")
    path.write_bytes(content)


def json_without_duplicates(raw):
    def unique(parts):
        mapping = {}
        for key, value in parts:
            require(key not in mapping, f"Duplicate JSON property: {key}")
            mapping[key] = value
        return mapping
    return json.loads(raw, object_pairs_hook=unique)


def prepare_manifest(manifest, assets):
    require(manifest["version"] == VERSION, "Wrong version in original latest.json.")
    platforms = manifest["platforms"]
    require(isinstance(platforms, dict) and FAMILIES <= platforms.keys(),
            "One or more default platform entries are missing.")
    aliases = {}
    for actual in assets:
        match = RENAMED.fullmatch(actual)
        if match:
            old = "MineHost" + match[1]
            require(old not in aliases, f"Ambiguous alias: {old}")
            aliases[old] = actual

    checks = {}
    for platform, entry in platforms.items():
        url = urlsplit(entry["url"])
        path, _, filename = url.path.rpartition("/")
        old = unquote(filename)
        require(url.scheme == "https" and url.netloc == "github.com"
                and path in SOURCE_PATHS and not url.query and not url.fragment
                and VALID_FILENAME.fullmatch(old),
                f"Unexpected GitHub URL for {platform}: {entry['url']}")
        resolved = {name for name in (old, aliases.get(old)) if name in assets}
        require(len(resolved) == 1, f"Missing or ambiguous release asset for {platform}: {old}")
        name = resolved.pop()
        require(name + ".sig" in assets, f"Missing signature file: {name}.sig")
        signature = entry["signature"].strip()
        require(bool(signature), f"Missing embedded signature for {platform}")
        require(name not in checks or checks[name] == signature,
                f"Conflicting signatures for {name}")
        checks[name] = signature
        entry["url"] = PUBLIC_URL + quote(name, safe="")
    return checks


def verify_files(assets, checks, directory):
    key = directory / "minehost.pub"
    key.write_bytes(base64.b64decode(PUBLIC_KEY, validate=True))
    for name, embedded in sorted(checks.items()):
        payload = directory / name
        signature_asset = directory / (name + ".sig")
        read_asset(assets[name], payload)
        read_asset(assets[signature_asset.name], signature_asset)
        require(signature_asset.read_text(encoding="ascii").strip() == embedded,
                f"Embedded signature differs from {signature_asset.name}")
        decoded = directory / (name + ".minisig")
        decoded.write_bytes(base64.b64decode(embedded, validate=True))
        subprocess.run(["minisign", "-Vm", str(payload), "-x", str(decoded),
                        "-p", str(key)], check=True, timeout=45)
        print(f"Verified signed bundle: {name}", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output-dir", type=Path, default=Path("minehost-v1.2.0-repair"),
                        help="new local output directory (must not already exist)")
    output = parser.parse_args().output_dir
    try:
        require(not output.exists(), f"Output directory already exists: {output}")
        for tool in ("gh", "minisign"):
            require(shutil.which(tool), f"Required command not installed: {tool}")
        endpoint = f"repos/{REPO}/releases/{RELEASE_ID}"
        release = json.loads(gh_api(endpoint))
        assets = asset_catalog(release)
        require("latest.json" in assets, "The draft does not contain latest.json.")
        with tempfile.TemporaryDirectory(prefix="minehost-updater-") as temp:
            directory = Path(temp)
            original = directory / "original.json"
            read_asset(assets["latest.json"], original)
            raw = original.read_bytes()
            manifest = json_without_duplicates(raw)
            checks = prepare_manifest(manifest, assets)
            verify_files(assets, checks, directory)
            fresh = json.loads(gh_api(endpoint))
            current_assets = asset_catalog(fresh)
            needed = {"latest.json", *checks, *(name + ".sig" for name in checks)}
            snapshot = lambda catalog: {n: (catalog[n]["id"], catalog[n]["digest"])
                                        for n in needed}
            require(snapshot(assets) == snapshot(current_assets),
                    "Draft files changed during verification; run again.")
            output.mkdir()
            (output / "latest.original.json").write_bytes(raw)
            (output / "latest.json").write_text(
                json.dumps(manifest, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
        print(f"Prepared {output / 'latest.json'}; nothing was uploaded or published.")
    except (KeyError, TypeError, ValueError, OSError, binascii.Error, subprocess.SubprocessError) as error:
        parser.exit(1, f"Stopped: {error}\n")


if __name__ == "__main__":
    main()
