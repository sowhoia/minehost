#!/usr/bin/env python3
"""One-off MineHost v1.2.0 recovery. No changes unless explicitly requested."""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import tempfile
import time

import prepare_minehost_1_2_0 as m

ROOT = f"repos/{m.REPO}"
REL = f"{ROOT}/releases/{m.RELEASE_ID}"
ASSET = f"{ROOT}/releases/assets"
PIN = json.loads(Path(__file__).with_name("minehost-v1.2.0-assets.json").read_text())
MERGED = "latest.json"
OLD = "latest.original-v1.2.0.json"
NEW = "latest.verified-v1.2.0.json"
PINNED = set(PIN) - {MERGED}
BUNDLES = {name[:-4] for name in PINNED if name.endswith(".sig")}


def read(endpoint, *flags):
    for attempt in range(3):
        try:
            return m.gh_api(endpoint, *flags)
        except (subprocess.CalledProcessError, subprocess.TimeoutExpired):
            if attempt == 2:
                raise
            time.sleep(2 ** attempt)


def digest(raw):
    return "sha256:" + hashlib.sha256(raw).hexdigest()


def current():
    release = json.loads(read(REL))
    m.require(release["id"] == m.RELEASE_ID and release["tag_name"] == m.TAG
              and not release["prerelease"], "Unexpected release")
    if release["draft"]:
        assets = m.asset_catalog(release)
    else:
        m.require(release.get("published_at"), "Unknown release state")
        assets = {a["name"]:a for a in release["assets"]}
    m.require(len(assets) == len(release["assets"])
              and set(assets) - PINNED <= {MERGED, OLD, NEW}, "Unexpected/partial assets")
    for name in PINNED:
        a = assets[name]
        m.require([a["id"], a["digest"]] == PIN[name] and a["state"] == "uploaded",
                  f"Original asset changed: {name}")
    # A lightweight or annotated tag must still resolve to the signed release commit.
    commit = json.loads(read(f"{ROOT}/commits/{m.TAG}"))
    m.require(commit["sha"] == m.COMMIT, "Release tag moved")
    return release, assets


def download(a):
    raw = read(f"{ASSET}/{int(a['id'])}", "-H", "Accept: application/octet-stream")
    m.require(len(raw) == a["size"] and digest(raw) == a["digest"], "Manifest digest mismatch")
    return raw


def checked_write(endpoint, method, *args):
    # Never automatically retry writes. On a lost response, rerun verification.
    subprocess.run(["gh","api","--hostname","github.com","--method",method,
                    "--silent",endpoint,*args], check=True, timeout=100)


def snapshot(assets):
    return {k:(v["id"], v["digest"]) for k,v in assets.items()}


def guard(before):
    rel, after = current()
    m.require(rel["draft"] and snapshot(before) == snapshot(after), "Draft changed concurrently")


def rename(assets, src, target):
    m.require(target not in assets, "Name already in use")
    guard(assets)
    checked_write(f"{ASSET}/{assets[src]['id']}", "PATCH", "-f", f"name={target}")
    rel, fresh = current()
    m.require(rel["draft"] and src not in fresh and fresh[target]["id"] == assets[src]["id"]
              and fresh[target]["digest"] == assets[src]["digest"], "Rename not confirmed")
    return fresh


def verify(assets, directory):
    source = assets.get(OLD, assets.get(MERGED))
    m.require(source is not None, "No recoverable original")
    if OLD in assets:
        m.require([source["id"], source["digest"]] == PIN[MERGED], "Unexpected backup")
    raw = download(source)
    manifest = m.json_without_duplicates(raw)
    checks = m.prepare_manifest(manifest, assets)
    for target, entry in manifest["platforms"].items():
        name = entry["url"].rsplit("/",1)[-1]
        prefix = {"linux-x86_64":"MineHost_linux", "windows-x86_64":"MineHost_windows",
                  "darwin-aarch64":"MineHost_macos-AppleSilicon"}
        family = next((k for k in prefix if target == k or target.startswith(k + "-")), None)
        m.require(family and name.startswith(prefix[family]), f"Platform mismatch: {target}")
        print(f"{target}: {name}", flush=True)
    for bundle in BUNDLES:
        if bundle not in checks:
            checks[bundle] = download(assets[bundle + ".sig"]).decode("ascii").strip()
    m.require(set(checks) == BUNDLES, "Unexpected bundle set")
    m.verify_files(assets, checks, directory)
    # Also verify the SHA-256 of the standalone disk image (not an updater bundle).
    for name in PINNED - BUNDLES:
        if not name.endswith(".sig"):
            m.read_asset(assets[name], directory / name)
    desired = (json.dumps(manifest, ensure_ascii=False, indent=2) + "\n").encode()
    if source["digest"] != PIN[MERGED][1]:
        m.require(source["name"] == MERGED and raw == desired,
                  "Unrecognized modified manifest; refusing to overwrite")
    for name in (NEW, MERGED):
        if name in assets and assets[name]["id"] != PIN[MERGED][0]:
            m.require(download(assets[name]) == desired, f"Unexpected replacement: {name}")
    print(f"Verified {len(checks)} signed bundles; desired manifest {digest(desired)}", flush=True)
    return desired


def repair(assets, desired, directory):
    if MERGED in assets and assets[MERGED]["digest"] != digest(desired):
        m.require([assets[MERGED]["id"], assets[MERGED]["digest"]] == PIN[MERGED],
                  "Unknown old latest.json")
        if NEW not in assets:
            path = directory / NEW
            path.write_bytes(desired)
            guard(assets)
            checked_write(f"https://uploads.github.com/{REL}/assets?name={NEW}", "POST",
                          "-H", "Content-Type: application/json", "--input", str(path))
            rel, assets = current()
            m.require(rel["draft"] and download(assets[NEW]) == desired, "Stage upload failed")
        assets = rename(assets, MERGED, OLD)
    if MERGED not in assets:
        m.require(OLD in assets and NEW in assets and download(assets[NEW]) == desired,
                  "Incomplete staged replacement")
        assets = rename(assets, NEW, MERGED)
    m.require(NEW not in assets and download(assets[MERGED]) == desired,
              "Failed to verify canonical manifest")
    if OLD in assets:
        backup = assets[OLD]
        m.require([backup["id"], backup["digest"]] == PIN[MERGED],
                  "Refusing to remove unknown asset")
        guard(assets)
        checked_write(f"{ASSET}/{backup['id']}", "DELETE")
    rel, final = current()
    m.require(rel["draft"] and set(final) == set(PIN) and download(final[MERGED]) == desired,
              "Final draft check failed")
    return final


def run(mode):
    release, assets = current()
    with tempfile.TemporaryDirectory(prefix="minehost-verify-") as tmp:
        directory = Path(tmp)
        desired = verify(assets, directory)
        if not release["draft"]:
            m.require(set(assets) == set(PIN) and download(assets[MERGED]) == desired,
                      "Published manifest mismatch; never modifying a published release")
            print("Already published; verified without changes")
            return
        if mode == "verify":
            print("Dry run only. No changes.")
            return
        final = repair(assets, desired, directory)
        print("Verified draft with repaired latest.json")
        if mode == "publish":
            guard(final)
            checked_write(REL, "PATCH", "-F", "draft=false", "-f", "make_latest=true")
            public, assets = current()
            m.require(not public["draft"] and download(assets[MERGED]) == desired,
                      "Publication not verified; inspect before rerunning")
            print("Published:", public["html_url"])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=["verify","repair","publish"], nargs="?", default="verify")
    run(parser.parse_args().mode)
