"""Writes the names of the messages a plugin can use, from the newest protocol file.

A name keeps its place forever, because plugins already built refer to it: new ones go at the end.
"""

import json
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
PACKETS = ROOT / "crates/plugins/src/packets"
SIDES = {
    "incoming": ("Incoming", "RECEIVED", "A message that arrives from the hotel.", "From the hotel"),
    "outgoing": ("Outgoing", "SENT", "A message that the client sends to the hotel.", "To the hotel"),
}


def refused(side: str) -> set[str]:
    text = (PACKETS / "refused.rs").read_text(encoding="utf-8")
    listed = re.search(rf"pub const {side}: &\[&str\] = &\[(.*?)\];", text, re.DOTALL)
    return set(re.findall(r'"(\w+)"', listed.group(1)))


def words(name: str) -> str:
    return " ".join(re.findall(r"[A-Z]+(?![a-z])|[A-Z][a-z]+|[a-z]+|\d+", name)).lower()


def main() -> None:
    newest = max((ROOT / "crates/proto/protocols").glob("[0-9]*.json"), key=lambda path: int(path.stem))
    protocol = json.loads(newest.read_text(encoding="utf-8"))
    for key, (kind, side, about, direction) in SIDES.items():
        file = PACKETS / f"{key}.rs"
        written = re.findall(r"^ {8}(\w+),$", file.read_text(encoding="utf-8"), re.MULTILINE) if file.exists() else []
        known = set(written) | refused(side)
        names = written + sorted(set(protocol[key]) - known)
        lines = [f"messages! {{\n    /// {about}\n    {kind} {{\n"]
        lines += [f"        /// {direction}: {words(name)}.\n        {name},\n" for name in names]
        file.write_text("".join(lines) + "    }\n}\n", encoding="utf-8", newline="\n")
        print(f"{key}: {len(names)} names, {len(names) - len(written)} new")


if __name__ == "__main__":
    main()
