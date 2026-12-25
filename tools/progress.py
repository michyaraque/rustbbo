import glob
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CODE = ROOT / "reference/html5/src/code"
ASSETS = ROOT / "reference/html5/src/assets"
PROTOCOLS = ROOT / "crates/proto/protocols"
OFFICIAL = "com"
DEAD = ROOT / "docs/migration/dead-messages.md"
DEAD_WINDOWS = ROOT / "docs/migration/dead-windows.md"
BLUEPRINT = ROOT / "docs/migration/blueprint.md"
PRETEND = ("client_demo", "client_plugins", "tests")
TESTS = re.compile(r"#\[cfg\(test\)\]\s*mod \w+ \{")
MACROS = r"(?:\w+_(?:message|composer|request))!\((.*?)\);"


def names(text):
    return set(re.findall(r"`(\w+)`", text))


def listed():
    text = DEAD.read_text(encoding="utf-8")
    dead, later = text.split("## Not in the official release yet")
    incoming, outgoing = dead.split("## Incoming")[1].split("## Outgoing")
    return names(incoming), names(outgoing), names(later)


def dead_windows():
    text = DEAD_WINDOWS.read_text(encoding="utf-8").split("\n## ", 1)[1]
    return names(text)


def official():
    release = json.loads((PROTOCOLS / "versions.json").read_text(encoding="utf-8"))["hotels"][OFFICIAL]
    messages = json.loads((PROTOCOLS / f"{release}.json").read_text(encoding="utf-8"))
    return release, set(messages["incoming"]), set(messages["outgoing"])


def protocol():
    release, events, composers = official()
    handled, sent = set(), set()
    for path in glob.glob(str(ROOT / "crates/**/*.rs"), recursive=True):
        text = Path(path).read_text(encoding="utf-8")
        written = set(re.findall(r'"(\w+)"', text))
        sent |= written & composers
        for block in re.findall(MACROS, text, re.S):
            sent |= set(re.findall(r"\b([A-Z]\w+)\b", block)) & composers
        parts = Path(path).relative_to(ROOT / "crates").parts
        if parts[0] in ("client", "proto") and "src" in parts and not any(name in Path(path).with_suffix("").parts for name in PRETEND):
            handled |= set(re.findall(r'"(\w+)"', TESTS.split(text)[0])) & events
    return release, (handled, events), (sent, composers)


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


def interfaces(later=frozenset()):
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
    dead = dead_windows()
    complain(DEAD_WINDOWS, "window", {"unknown": dead - set(layouts), "already ported": dead & ported})
    used = ((set(layouts) & referenced) | ported) - later - dead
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


def share(done, total):
    return f"{done}/{total} {done / total * 100:.1f}%"


def complain(page, title, problems):
    for problem, wrong in problems.items():
        if wrong:
            print(f"{page.name}: {title} {problem}: {', '.join(sorted(wrong))}")


def count(title, done, known, dead):
    complain(DEAD, title, {"unknown": dead - known, "already handled": dead & done})
    live = known - dead
    print(f"{title} {share(len(done & live), len(live))} ({len(dead & known)} dead of {len(known)})")
    if live - done:
        print(f"  still to do: {', '.join(sorted(live - done))}")
    return len(done & live), len(live)


def main():
    if not CODE.exists():
        sys.exit(f"missing {CODE}")
    release, (handled, events), (sent, composers) = protocol()
    dead_events, dead_composers, later = listed()
    print(f"release {release}")
    incoming = count("incoming", handled, events, dead_events)
    outgoing = count("outgoing", sent, composers, dead_composers)
    messages = (incoming[0] + outgoing[0], incoming[1] + outgoing[1])
    ported, layouts, bundles = interfaces(later)
    done, items = roadmap()
    print(f"protocol {share(*messages)}")
    print(f"interfaces {share(ported, layouts)} ({len(dead_windows())} dead)")
    print(f"port {share(messages[0] + ported, messages[1] + layouts)}")
    print(f"roadmap {share(done, items)}")
    print()
    for bundle, (done_in, total_in, missing) in sorted(bundles.items()):
        print(f"  {bundle:30} {done_in:4}/{total_in:<4} {done_in / total_in * 100:5.1f}%")
        if "--missing" in sys.argv:
            for name in sorted(missing):
                print(f"      - {name}")


main()
