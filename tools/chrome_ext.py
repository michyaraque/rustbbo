import argparse
import gzip
import json
import re
import shutil
import subprocess
import sys
import zipfile
from pathlib import Path

root = Path(__file__).resolve().parent.parent
ext_dir = root / "chrome-extension"
wasm_dir = ext_dir / "wasm"
icons_dir = ext_dir / "icons"
icon_src = root / "crates/client/branding/icon.png"
target_triple = "wasm32-unknown-unknown"
icon_sizes = (16, 48, 128)


def run_cmd(*parts):
    print("+", " ".join(map(str, parts)), flush=True)
    subprocess.run([str(part) for part in parts], cwd=root, check=True)


def fmt_mb(size):
    return f"{size / 1e6:.2f} MB"


def clean_version(raw):
    stripped = raw.strip().lstrip("vV")
    nums = re.findall(r"\d+", stripped)[:4]
    if not nums:
        sys.exit(f"invalid extension version: {raw}")
    return ".".join(str(int(n)) for n in nums)


def stamp_version(raw):
    version = clean_version(raw)
    manifest_path = ext_dir / "manifest.json"
    data = json.loads(manifest_path.read_text(encoding="utf-8"))
    data["version"] = version
    manifest_path.write_text(json.dumps(data, indent=2) + "\n", encoding="utf-8", newline="\n")
    return version


def build_icons(force=False):
    if not force and all((icons_dir / f"icon{size}.png").is_file() for size in icon_sizes):
        return
    if not icon_src.is_file():
        sys.exit(f"missing source icon: {icon_src}")
    icons_dir.mkdir(parents=True, exist_ok=True)
    pil_image = None
    try:
        from PIL import Image
        pil_image = Image
    except ImportError:
        pil_image = None

    if pil_image is not None:
        with pil_image.open(icon_src) as img:
            rgba = img.convert("RGBA")
            resampling = getattr(pil_image, "Resampling", pil_image)
            lanczos = getattr(resampling, "LANCZOS", getattr(pil_image, "ANTIALIAS", 1))
            for size in icon_sizes:
                out_path = icons_dir / f"icon{size}.png"
                resized = rgba.resize((size, size), lanczos)
                resized.save(out_path, format="PNG")
    else:
        for size in icon_sizes:
            shutil.copyfile(icon_src, icons_dir / f"icon{size}.png")


def collect_manifest_assets(data):
    refs = []
    for path in (data.get("icons") or {}).values():
        refs.append(path)
    action = data.get("action") or {}
    if action.get("default_popup"):
        refs.append(action["default_popup"])
    for path in (action.get("default_icon") or {}).values():
        refs.append(path)
    bg = data.get("background") or {}
    if bg.get("service_worker"):
        refs.append(bg["service_worker"])
    for entry in data.get("web_accessible_resources") or []:
        for path in entry.get("resources") or []:
            refs.append(path)
    return sorted(set(refs))


def validate_extension(require_wasm=False):
    manifest_path = ext_dir / "manifest.json"
    if not manifest_path.is_file():
        sys.exit(f"missing manifest: {manifest_path}")
    try:
        data = json.loads(manifest_path.read_text(encoding="utf-8"))
    except json.JSONDecodeError as exc:
        sys.exit(f"invalid manifest.json: {exc}")

    if data.get("manifest_version") != 3:
        sys.exit("manifest_version must be 3")

    missing = []
    for rel in collect_manifest_assets(data):
        if not (ext_dir / rel).is_file():
            missing.append(rel)

    for extra in ("client.js", "client.css", "popup.js", "popup.css"):
        if not (ext_dir / extra).is_file():
            missing.append(extra)

    wasm_files = ("wasm/web.js", "wasm/web_bg.wasm")
    missing_wasm = [rel for rel in wasm_files if not (ext_dir / rel).is_file()]
    if require_wasm:
        missing.extend(missing_wasm)

    if missing:
        sys.exit("missing extension assets: " + ", ".join(missing))

    if missing_wasm:
        print("manifest.json valid (wasm artifacts not built yet)")
    else:
        wasm_bytes = (ext_dir / "wasm/web_bg.wasm").read_bytes()
        print(
            f"manifest.json valid (wasm {fmt_mb(len(wasm_bytes))}, "
            f"gzip {fmt_mb(len(gzip.compress(wasm_bytes, 9)))})"
        )


def build_wasm(dev):
    profile, folder = ("dev", "debug") if dev else ("web", "web")
    run_cmd("cargo", "build", "--locked", "-p", "web", "--target", target_triple, "--profile", profile)
    if wasm_dir.exists():
        shutil.rmtree(wasm_dir)
    wasm_dir.mkdir(parents=True, exist_ok=True)
    module_path = root / "target" / target_triple / folder / "web.wasm"
    extra_flags = [] if dev else ["--remove-name-section"]
    run_cmd(
        "wasm-bindgen",
        module_path,
        "--target",
        "web",
        "--no-typescript",
        *extra_flags,
        "--out-dir",
        wasm_dir,
    )


def pack_zip(out_path, version_override=None):
    target = Path(out_path)
    target.parent.mkdir(parents=True, exist_ok=True)
    manifest_bytes = None
    if version_override:
        version = clean_version(version_override)
        data = json.loads((ext_dir / "manifest.json").read_text(encoding="utf-8"))
        data["version"] = version
        manifest_bytes = (json.dumps(data, indent=2) + "\n").encode("utf-8")

    files = sorted(
        p for p in ext_dir.rglob("*")
        if p.is_file() and not any(part.startswith(".") or part == "__pycache__" for part in p.relative_to(ext_dir).parts)
    )
    with zipfile.ZipFile(target, "w", compression=zipfile.ZIP_DEFLATED, compresslevel=9) as archive:
        for path in files:
            rel = path.relative_to(ext_dir).as_posix()
            if rel == "manifest.json" and manifest_bytes is not None:
                archive.writestr(rel, manifest_bytes)
            else:
                archive.write(path, rel)
    print(f"packaged {target} ({fmt_mb(target.stat().st_size)})")


def main():
    parser = argparse.ArgumentParser(description="Builds and packages the Rustbbo Chrome extension.")
    parser.add_argument("--dev", action="store_true", help="build with the dev cargo profile")
    parser.add_argument("--icons", action="store_true", help="generate extension icons only")
    parser.add_argument("--check", action="store_true", help="validate manifest and assets without building wasm")
    parser.add_argument("--require-wasm", action="store_true", help="fail --check if wasm artifacts are missing")
    parser.add_argument("--version", help="version string for manifest.json in the packaged archive")
    parser.add_argument("--zip", type=Path, help="package the built extension into a zip archive")
    args = parser.parse_args()

    if args.icons:
        build_icons(force=True)
        print(f"icons written to {icons_dir}")
        return

    if args.check:
        validate_extension(require_wasm=args.require_wasm)
        return

    build_icons(force=False)
    build_wasm(args.dev)
    validate_extension(require_wasm=True)
    if args.zip:
        pack_zip(args.zip, version_override=args.version)
    elif args.version:
        stamp_version(args.version)


if __name__ == "__main__":
    main()
