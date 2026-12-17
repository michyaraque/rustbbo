import glob
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
MESSAGES = ROOT / "reference/html5/src/code/game/communication/HabboMessages.js"
BLUEPRINT = ROOT / "docs/migration/blueprint.md"
SUFFIXES = ("MessageEvent", "MessageComposer", "Event", "Composer")


def normalize(name):
    for suffix in SUFFIXES:
        if name.endswith(suffix):
            name = name[: -len(suffix)]
            break
    return name.replace("Habbo", "")


def protocol():
    source = MESSAGES.read_text(encoding="utf-8")
    events = {normalize(n) for n in re.findall(r"this\.events\[\d+\]\s*=\s*(\w+)", source)}
    composers = {normalize(n) for n in re.findall(r"this\.composers\[\d+\]\s*=\s*(\w+)", source)}
    handled, sent = set(), set()
    for path in glob.glob(str(ROOT / "crates/**/*.rs"), recursive=True):
        text = Path(path).read_text(encoding="utf-8")
        for block in re.findall(r"\.packets\(&\[(.*?)\]\)", text, re.S):
            handled |= set(re.findall(r'"(\w+)"', block))
        for block in re.findall(r"(?:PACKETS|HANDLED)[^=]*=\s*&?\[(.*?)\];", text, re.S):
            handled |= set(re.findall(r'"(\w+)"', block))
        sent |= set(re.findall(r'"(\w+)"', text)) & composers
        for block in re.findall(r"(?:user_id_message|empty_message)!\((.*?)\);", text, re.S):
            sent |= set(re.findall(r"\b([A-Z]\w+)\b", block)) & composers
    return len(events & handled), len(events), len(composers & sent), len(composers)


def roadmap():
    text = BLUEPRINT.read_text(encoding="utf-8")
    section = text.split("## 3. Roadmap")[1].split("## 4.")[0]
    return len(re.findall(r"^- \[x\]", section, re.M)), len(re.findall(r"^- \[[ x]\]", section, re.M))


def main():
    if not MESSAGES.exists():
        sys.exit(f"missing {MESSAGES}")
    handled, events, sent, composers = protocol()
    done, items = roadmap()
    covered = (handled + sent) / (events + composers) * 100
    print(f"incoming {handled}/{events} {handled / events * 100:.1f}%")
    print(f"outgoing {sent}/{composers} {sent / composers * 100:.1f}%")
    print(f"protocol {covered:.1f}%")
    print(f"roadmap {done}/{items} {done / items * 100:.1f}%")


main()
