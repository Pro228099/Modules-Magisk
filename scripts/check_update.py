#!/usr/bin/env python3
"""Проверяет, что update.json совпадает с module/module.prop."""
import json
import pathlib
import sys

root = pathlib.Path(__file__).resolve().parent.parent

prop = {}
for line in (root / "module/module.prop").read_text(encoding="utf-8").splitlines():
    if "=" in line:
        key, value = line.split("=", 1)
        prop[key.strip()] = value.strip()

update = json.loads((root / "update.json").read_text(encoding="utf-8"))

errors = []
if update.get("version") != prop.get("version"):
    errors.append("version: update.json=%r module.prop=%r" % (update.get("version"), prop.get("version")))
if str(update.get("versionCode")) != prop.get("versionCode"):
    errors.append("versionCode: update.json=%r module.prop=%r" % (update.get("versionCode"), prop.get("versionCode")))

expected_path = "/releases/download/%s/" % prop.get("version")
if expected_path not in str(update.get("zipUrl", "")):
    errors.append("zipUrl does not point to %s: %r" % (prop.get("version"), update.get("zipUrl")))

if errors:
    print("\n".join(errors), file=sys.stderr)
    sys.exit(1)

print("update.json matches module.prop")
