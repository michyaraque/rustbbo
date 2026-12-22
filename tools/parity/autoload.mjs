import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import vm from "node:vm";
import { Attr, Element, Text, parseDocument, serialize } from "./xml_nodes.mjs";

const SEED_BITS = (1n << 64n) - 1n;

export class Dice {
  constructor(seed) {
    this.state = BigInt(seed) | 1n;
  }

  unit() {
    let x = this.state;
    x ^= (x << 13n) & SEED_BITS;
    x ^= x >> 7n;
    x ^= (x << 17n) & SEED_BITS;
    this.state = x;
    return Number(x >> 11n) / 2 ** 53;
  }
}

function declarations(root) {
  const found = new Map();
  const walk = (folder) => {
    for (const entry of readdirSync(folder, { withFileTypes: true })) {
      const path = join(folder, entry.name);
      if (entry.isDirectory()) walk(path);
      else if (entry.name.endsWith(".js"))
        for (const [, name] of readFileSync(path, "utf8").matchAll(/^(?:var|let|const|(?:async )?function\*?|class) ([\w$]+)/gm))
          if (!found.has(name)) found.set(name, path);
    }
  };
  walk(root);
  return found;
}

export class Legacy {
  constructor(root, stubs = {}) {
    this.files = declarations(root);
    this.loaded = new Set();
    const math = Object.create(Math, Object.getOwnPropertyDescriptors(Math));
    math.random = () => this.dice.unit();
    this.dice = new Dice(1);
    this.context = vm.createContext({
      console, Element, Attr, Text, TextEncoder, TextDecoder, URL, Math: math,
      setTimeout: () => 0, setInterval: () => 0, clearTimeout: () => {}, clearInterval: () => {},
      __name: (value) => value,
      serializeDomNode: serialize,
      xmlFactory: (text) => this.xml(String(text)),
      ...stubs,
    });
  }

  xml(text) {
    return new (this.get("XML"))(parseDocument(text));
  }

  load(name) {
    const path = this.files.get(name);
    if (path == null || this.loaded.has(path)) throw new Error(`${name} is not in the reference`);
    this.loaded.add(path);
    this.retry(() => vm.runInContext(readFileSync(path, "utf8"), this.context, { filename: path }));
  }

  retry(run) {
    for (;;) {
      try {
        return run();
      } catch (error) {
        const name = /^([\w$]+) is not defined$/.exec(error?.message ?? "")?.[1];
        if (name == null) throw error;
        this.load(name);
      }
    }
  }

  get(name) {
    if (!(name in this.context)) this.load(name);
    return this.context[name];
  }
}

