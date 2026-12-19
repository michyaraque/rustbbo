import glob
import os
import re

ROOT = 'reference/html5/src/code/game/roomevents/wired_setup'
HOLDERS = {
    'trigger': ('triggerconfs/TriggerConfs.js', 'triggerconfs/TriggerConfCodes.js', 'Trigger'),
    'action': ('actiontypes/ActionTypes.js', 'actiontypes/ActionTypeCodes.js', 'Action'),
    'condition': ('conditions/ConditionTypes.js', 'conditions/ConditionCodes.js', 'Condition'),
    'addon': ('addons/AddonTypes.js', 'addons/AddonCodes.js', 'Addon'),
    'selector': ('selectors/SelectorTypes.js', 'selectors/SelectorCodes.js', 'Selector'),
    'variable': ('variables/VariableTypes.js', 'variables/VariableCodes.js', 'Variable'),
}
SPECS = ['crates/client/src/modules/game_wired/elements/effects.rs', 'crates/client/src/modules/game_wired/elements/rules.rs']


def classes():
    found = {}
    for path in glob.glob(ROOT + '/**/*.js', recursive=True):
        source = open(path, encoding='utf-8').read()
        for m in re.finditer(r'var (\w+) = class', source):
            found[m.group(1)] = (path, source)
    return found


def code_of(name, found, codes, variant):
    while name in found:
        source = found[name][1]
        for getter in ('code', 'negativeCode'):
            m = re.search(r'get ' + getter + r'\(\) \{\s*return ([^;]+);', source)
            if not m:
                continue
            picked = re.findall(r'\w+Codes\.(\w+)', m.group(1))
            if len(picked) == 2 and '?' in m.group(1):
                picked = [picked[0] if variant == 'true' else picked[1]]
            for key in picked:
                if key in codes:
                    return int(codes[key])
        parent = re.search(r'class \w* ?extends (\w+)', source)
        name = parent.group(1) if parent else None
    return None


def main():
    found = classes()
    ported_source = ''.join(open(p, encoding='utf-8').read() for p in SPECS)
    ported = {(k, int(c)) for k, c in re.findall(r'\(\s*(Trigger|Action|Condition|Addon|Selector|Variable),\s*(\d+)', ported_source)}
    total = done = 0
    for family, (holder, code_file, kind) in HOLDERS.items():
        codes = dict(re.findall(r'static (\w+) = (-?[\d.e]+);', open(os.path.join(ROOT, code_file)).read()))
        codes = {k: int(float(v)) for k, v in codes.items()}
        names = re.findall(r'new (\w+)\((true|false)?\)', open(os.path.join(ROOT, holder)).read())
        missing = []
        for name, variant in names:
            code = code_of(name, found, codes, variant)
            if (kind, code) not in ported:
                missing.append((code, name, found.get(name, ('?', ''))[0]))
        total += len(names)
        done += len(names) - len(missing)
        print(f'{family}: {len(names) - len(missing)}/{len(names)}')
        for code, name, path in missing:
            print(f'  missing {code} {name} ({path})')
    print(f'wired elements {done}/{total}')


if __name__ == '__main__':
    main()
