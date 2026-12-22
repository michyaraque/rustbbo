import argparse
import gzip
import hashlib
import shutil
import subprocess
import sys
from html import escape
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SITE = ROOT / "crates/web/site"
ICON = ROOT / "crates/client/branding/icon.png"
TARGET = "wasm32-unknown-unknown"
OUT = ROOT / "target/site"
WASM = "web_bg.wasm"


def run(*command):
    print("+", " ".join(map(str, command)), flush=True)
    subprocess.run([str(part) for part in command], cwd=ROOT, check=True)


def megabytes(size):
    return f"{size / 1e6:.2f} MB"


def build(args):
    profile, folder = ("dev", "debug") if args.dev else ("web", "web")
    run("cargo", "build", "--locked", "-p", "web", "--target", TARGET, "--profile", profile)
    out = args.out.resolve()
    if out.exists():
        if not (out / WASM).exists() and any(out.iterdir()):
            sys.exit(f"{out} is not a site this tool built")
        shutil.rmtree(out)
    shutil.copytree(SITE, out)
    shutil.copy(ICON, out / "icon.png")
    module = ROOT / "target" / TARGET / folder / "web.wasm"
    names = [] if args.dev else ["--remove-name-section"]
    run("wasm-bindgen", module, "--target", "web", "--no-typescript", *names, "--out-dir", out)
    content = (out / WASM).read_bytes()
    page = out / "index.html"
    text = page.read_text(encoding="utf-8")
    text = text.replace("{{build}}", hashlib.sha256(content).hexdigest()[:12]).replace("{{gamedata}}", escape(args.gamedata))
    page.write_text(text, encoding="utf-8", newline="\n")
    print(f"{out}: wasm {megabytes(len(content))}, gzip {megabytes(len(gzip.compress(content, 9)))}")


def serve(args):
    base = "/" + args.base.strip("/") + "/"

    class Handler(SimpleHTTPRequestHandler):
        def translate_path(self, path):
            return super().translate_path("/" + path[len(base):]) if path.startswith(base) else str(args.out / "missing")

        def end_headers(self):
            self.send_header("Cache-Control", "no-cache")
            super().end_headers()

        def log_message(self, *_):
            pass

    ThreadingHTTPServer.request_queue_size = 128
    server = ThreadingHTTPServer(("127.0.0.1", args.port), lambda *a: Handler(*a, directory=str(args.out)))
    print(f"http://127.0.0.1:{args.port}{base}", flush=True)
    server.serve_forever()


def main():
    parser = argparse.ArgumentParser(description="Builds the browser version and serves it as GitHub Pages would.")
    commands = parser.add_subparsers(required=True)
    builder = commands.add_parser("build")
    builder.add_argument("--dev", action="store_true", help="quick unoptimized build")
    builder.add_argument("--gamedata", default="", help="address of a gamedata copy other pages may read; {hotel} becomes the hotel")
    builder.set_defaults(run=build)
    server = commands.add_parser("serve")
    server.add_argument("--port", type=int, default=8080)
    server.add_argument("--base", default="rustbbo", help="path the site is served under")
    server.set_defaults(run=serve)
    for command in (builder, server):
        command.add_argument("--out", type=Path, default=OUT)
    args = parser.parse_args()
    args.run(args)


if __name__ == "__main__":
    main()
