import argparse
import gzip
import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
LIST = ROOT / "crates/client/src/modules/client_toolbar/licenses/libraries.json.gz"
PACKAGES = ["client", "web"]
FILE_NAMES = ("license", "licence", "copying", "unlicense", "notice", "copyright")
FONTS = [["Ubuntu Mono", "0.80", "Ubuntu Font Licence 1.0", ROOT / "crates/client/fonts/LICENCE.txt"]]
LOGOS = ROOT / "crates/client/src/modules/client_assistant/logos/LICENSE.txt"
PICTURES = [["Lobe Icons", "1.107.0", "MIT", LOGOS]]
PREFERRED = ("mit", "zlib", "isc", "bsd", "apache", "unicode")


def cargo(*arguments):
    done = subprocess.run(["cargo", *arguments], cwd=ROOT, check=True, capture_output=True)
    return done.stdout.decode("utf-8")


def shipped():
    packages = [flag for name in PACKAGES for flag in ("-p", name)]
    tree = cargo("tree", "--locked", *packages, "-e", "normal", "--target", "all", "--prefix", "none", "-f", "{p}")
    lines = (line.split() for line in tree.splitlines() if line.strip())
    return {(words[0], words[1].removeprefix("v")) for words in lines}


def rank(path):
    name = path.name.lower()
    return next((at for at, kind in enumerate(PREFERRED) if kind in name), len(PREFERRED)), name


def offers_a_choice(package):
    kind = package["license"] or ""
    return " OR " in kind or "/" in kind


def license_text(package):
    folder = Path(package["manifest_path"]).parent
    named = folder / package["license_file"] if package["license_file"] else None
    if named and named.is_file():
        files = [named]
    else:
        files = sorted((path for path in folder.iterdir() if path.is_file() and path.name.lower().startswith(FILE_NAMES)), key=rank)
    if files:
        chosen = files[:1] if offers_a_choice(package) else files
        return "\n\n".join(path.read_text(encoding="utf-8", errors="replace").strip() for path in chosen)
    return "\n".join(filter(None, [package["license"], ", ".join(package["authors"]), package["repository"]]))


def entries():
    wanted = shipped()
    packages = json.loads(cargo("metadata", "--locked", "--format-version", "1"))["packages"]
    outside = [package for package in packages if package["source"] and (package["name"], package["version"]) in wanted]
    outside.sort(key=lambda package: (package["name"].lower(), package["version"]))
    fonts = [[name, version, kind, path.read_text(encoding="utf-8").strip()] for name, version, kind, path in FONTS + PICTURES]
    return fonts + [
        [package["name"], package["version"], package["license"] or "see the text", license_text(package).replace("\r\n", "\n")]
        for package in outside
    ]


def main():
    parser = argparse.ArgumentParser(description="Writes the licences of the dependencies in Cargo.lock for the licences window")
    parser.add_argument("--check", action="store_true", help="fail when the list no longer matches Cargo.lock")
    check = parser.parse_args().check
    found = entries()
    if check:
        known = json.loads(gzip.decompress(LIST.read_bytes())) if LIST.exists() else []
        if [entry[:2] for entry in known] != [entry[:2] for entry in found]:
            sys.exit("the licences are out of date: run python tools/licenses.py")
        return
    text = json.dumps(found, ensure_ascii=False, separators=(",", ":"))
    LIST.write_bytes(gzip.compress(text.encode("utf-8"), 9, mtime=0))
    print(f"{len(found)} libraries, {len(text) // 1024} KiB, {LIST.stat().st_size // 1024} KiB packed")


if __name__ == "__main__":
    main()
