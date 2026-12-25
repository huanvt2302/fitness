"""Reads lines "library group:name:version" and fails when osv.dev lists an advisory that is not excepted."""

import json
import sys
import urllib.request

URL = "https://api.osv.dev/v1/querybatch"


def main() -> int:
    with open(sys.argv[1], encoding="utf-8") as file:
        excepted = {line.split()[0] for line in file if line.strip() and not line.startswith("#")}
    libraries = [line.split()[1] for line in sys.stdin if line.startswith("library ")]
    if len(libraries) < 20:
        print(f"Only {len(libraries)} libraries were listed, so something is wrong", file=sys.stderr)
        return 1
    queries = []
    for library in libraries:
        name, version = library.rsplit(":", 1)
        queries.append({"package": {"ecosystem": "Maven", "name": name}, "version": version})
    body = json.dumps({"queries": queries}).encode()
    request = urllib.request.Request(URL, body, {"Content-Type": "application/json"})
    with urllib.request.urlopen(request, timeout=60) as answer:
        results = json.load(answer)["results"]
    if len(results) != len(libraries):
        print("The answer is not complete", file=sys.stderr)
        return 1
    found = [
        (library, advisory["id"])
        for library, result in zip(libraries, results)
        for advisory in result.get("vulns", [])
    ]
    for library, advisory in found:
        note = " (excepted)" if advisory in excepted else ""
        print(f"{library}: https://osv.dev/{advisory}{note}")
    open_ones = [advisory for _, advisory in found if advisory not in excepted]
    print(f"{len(libraries)} libraries, {len(open_ones)} open advisories")
    return 1 if open_ones else 0


sys.exit(main())
