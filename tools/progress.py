import glob
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CODE = ROOT / "reference/html5/src/code"
ASSETS = ROOT / "reference/html5/src/assets"
MESSAGES = CODE / "game/communication/HabboMessages.js"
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
    events = {normalize(n) for n in re.findall(r"this\.events\[[\de]+\]\s*=\s*(\w+)", source)}
    composers = {normalize(n) for n in re.findall(r"this\.composers\[[\de]+\]\s*=\s*(\w+)", source)}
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


def view_name(reference):
    base = reference[:-4] if reference.endswith("_xml") else reference
    snake = re.sub(r"(?<=[a-z0-9])(?=[A-Z])", "_", base).lower()
    return snake.replace("habbopedia", "pages").replace("habbo_", "")


def layout_names():
    names, views = {}, {}
    for path in sorted(ASSETS.glob("*/*.xml")):
        head = path.read_text(encoding="utf-8", errors="ignore")[:400]
        root = re.search(r"<(?![?!])([A-Za-z_]+)", head)
        if root and root.group(1) == "layout":
            key = re.sub(r"[^a-z0-9]", "_", path.stem.lower())
            names.setdefault(key, path.parent.name)
            views.setdefault(view_name(re.sub(r"[^A-Za-z0-9]", "_", path.stem)), key)
    return names, views


def strip_xml(name):
    name = name.lower()
    return name[:-4] if name.endswith("_xml") else name


REPLACED = {
    "settings", "setting_category", "me_menu_sound_settings", "toolbar_chat_settings", "me_menu_other_settings",
    "me_menu_account_connections", "custom_word_filter_settings", "custom_word_filter_item", "updating_timestamp",
}


def interfaces():
    layouts, views = layout_names()
    referenced = set()
    for path in CODE.rglob("*.js"):
        referenced |= {strip_xml(s) for s in re.findall(r"[\"'`]([A-Za-z0-9_]+)[\"'`]", path.read_text(encoding="utf-8", errors="ignore"))}
    ported = set()
    for path in glob.glob(str(ROOT / "crates/**/*.rs"), recursive=True):
        text = Path(path).read_text(encoding="utf-8")
        ported |= {strip_xml(s) for s in re.findall(r'"([A-Za-z0-9_]+_xml)"', text)}
        ported |= {strip_xml(n) for n in re.findall(r'\bparse\([^()"]*"([A-Za-z0-9_]+)"', text)}
    ported |= {views[Path(p).stem] for p in glob.glob(str(ROOT / "crates/client/src/modules/**/views/*.html"), recursive=True) if Path(p).stem in views}
    ported |= REPLACED
    ported &= set(layouts)
    used = (set(layouts) & referenced) | ported
    bundles = {}
    for name in used:
        entry = bundles.setdefault(layouts[name], [0, 0, []])
        entry[1] += 1
        if name in ported:
            entry[0] += 1
        else:
            entry[2].append(name)
    return len(ported), len(used), bundles


def roadmap():
    text = BLUEPRINT.read_text(encoding="utf-8")
    section = text.split("## 3. Roadmap")[1].split("## 4.")[0]
    return len(re.findall(r"^- \[x\]", section, re.M)), len(re.findall(r"^- \[[ x]\]", section, re.M))


def main():
    if not MESSAGES.exists():
        sys.exit(f"missing {MESSAGES}")
    handled, events, sent, composers = protocol()
    ported, layouts, bundles = interfaces()
    done, items = roadmap()
    covered = (handled + sent) / (events + composers) * 100
    print(f"incoming {handled}/{events} {handled / events * 100:.1f}%")
    print(f"outgoing {sent}/{composers} {sent / composers * 100:.1f}%")
    print(f"protocol {covered:.1f}%")
    print(f"interfaces {ported}/{layouts} {ported / layouts * 100:.1f}%")
    print(f"roadmap {done}/{items} {done / items * 100:.1f}%")
    print()
    for bundle, (done_in, total_in, missing) in sorted(bundles.items()):
        print(f"  {bundle:30} {done_in:4}/{total_in:<4} {done_in / total_in * 100:5.1f}%")
        if "--missing" in sys.argv:
            for name in sorted(missing):
                print(f"      - {name}")


main()
