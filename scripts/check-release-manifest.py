"""Compares the finished manifest of a release (`aapt2 dump xmltree`, on standard input) with what is allowed.

usage: check-release-manifest.py <allowed> [<last version code>]
"""

import re
import sys

ELEMENT = re.compile(r"^( *)E: ([\w-]+)")
ATTRIBUTE = re.compile(r'^ *A: (?:.*:)?(\w+)(?:\(0x\w+\))?=(?:"([^"]*)"|(\S+))')
FORBIDDEN = re.compile(r"ACCESS_BACKGROUND_LOCATION|AD_ID|\.health\.WRITE_")


def elements(lines):
    """Each element as (name, attributes)."""
    found = []
    for line in lines:
        if match := ELEMENT.match(line):
            found.append((match[2], {}))
        elif (match := ATTRIBUTE.match(line)) and found:
            found[-1][1].setdefault(match[1], match[2] if match[2] is not None else match[3])
    return found


def problems(found, allowed, last_version):
    for flag in ("debuggable", "allowBackup", "usesCleartextTraffic"):
        value = next(values for name, values in found if name == "application").get(flag, "false")
        # Without the attribute, Android allows a backup.
        if value != "false" or (flag == "allowBackup" and not any(flag in v for _, v in found)):
            yield f"{flag} is {value}"
    has = {f"permission {v['name']}" for name, v in found if name.startswith("uses-permission")}
    kinds = ("activity", "activity-alias", "service", "receiver", "provider")
    has |= {f"exported {v['name']}" for name, v in found if name in kinds and v.get("exported") == "true"}
    yield from (f"new: {item}" for item in sorted(has - allowed))
    yield from (f"missing: {item}" for item in sorted(allowed - has))
    yield from (f"never allowed: {item}" for item in sorted(has) if FORBIDDEN.search(item))
    version = int(next(values for name, values in found if name == "manifest")["versionCode"])
    if version <= last_version:
        yield f"the version code {version} is not above {last_version}"


def main() -> int:
    with open(sys.argv[1], encoding="utf-8") as file:
        allowed = {line.strip() for line in file if line.strip() and not line.startswith("#")}
    last_version = int(sys.argv[2]) if len(sys.argv) > 2 and sys.argv[2] else 0
    wrong = list(problems(elements(sys.stdin), allowed, last_version))
    for problem in wrong:
        print(f"Manifest: {problem}", file=sys.stderr)
    return 1 if wrong else 0


sys.exit(main())
