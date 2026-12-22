const ENTITIES = { amp: "&", lt: "<", gt: ">", quot: '"', apos: "'" };
const decode = (text) =>
  text.replace(/&(#x?[0-9a-f]+|\w+);/gi, (whole, name) =>
    name[0] === "#" ? String.fromCodePoint(Number(name[1] === "x" ? `0${name.slice(1)}` : name.slice(1))) : (ENTITIES[name] ?? whole),
  );

export class Element {
  constructor(tagName, attributes = new Map()) {
    this.tagName = tagName;
    this.attributes = attributes;
    this.children = [];
    this.text = "";
  }
  get ownerDocument() {
    return { createElement: (name) => new Element(name) };
  }
  getAttribute(name) {
    return this.attributes.get(name) ?? null;
  }
  hasAttribute(name) {
    return this.attributes.has(name);
  }
  setAttribute(name, value) {
    this.attributes.set(name, String(value));
  }
  appendChild(child) {
    this.children.push(child);
  }
  get textContent() {
    return this.text + this.children.map((child) => child.textContent).join("");
  }
  set textContent(value) {
    this.text = value;
    this.children = [];
  }
  getElementsByTagName(name) {
    return this.children.flatMap((child) => [...(child.tagName === name ? [child] : []), ...child.getElementsByTagName(name)]);
  }
}

const TOKENS = /<!--[\s\S]*?-->|<\?[\s\S]*?\?>|<\/([^\s>]+)\s*>|<([^\s/>]+)((?:\s+[^\s=]+\s*=\s*(?:"[^"]*"|'[^']*'))*)\s*(\/?)>|([^<]+)/g;

export class DOMParser {
  parseFromString(text) {
    const root = new Element("#document");
    const open = [root];
    for (const [, closed, name, attributes, empty, content] of text.matchAll(TOKENS)) {
      if (closed != null) open.pop();
      else if (content != null) open.at(-1).text += decode(content);
      else if (name != null) {
        const pairs = [...attributes.matchAll(/([^\s=]+)\s*=\s*(?:"([^"]*)"|'([^']*)')/g)];
        const element = new Element(name, new Map(pairs.map(([, key, double, single]) => [key, decode(double ?? single)])));
        open.at(-1).children.push(element);
        if (empty === "") open.push(element);
      }
    }
    return { documentElement: root.children[0] };
  }
}
