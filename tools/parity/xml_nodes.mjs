const ENTITIES = { amp: "&", lt: "<", gt: ">", quot: '"', apos: "'" };
const decode = (text) => text.replace(/&(#x?[0-9a-fA-F]+|\w+);/g, (all, name) => {
  if (name[0] !== "#") return ENTITIES[name] ?? all;
  return String.fromCodePoint(name[1] === "x" ? parseInt(name.slice(2), 16) : parseInt(name.slice(1), 10));
});

export class Attr {
  constructor(name, value) {
    this.name = name;
    this.value = value;
  }
}

export class Text {
  constructor(data) {
    this.data = data;
  }
}

export class Element {
  constructor(tagName) {
    this.tagName = tagName;
    this.localName = tagName;
    this.children = [];
    this.attributes = [];
    this.textContent = "";
    this.ownerDocument = { createElement: (name) => new Element(name), importNode: (node) => node };
  }

  getAttributeNode(name) {
    return this.attributes.find((attribute) => attribute.name === name) ?? null;
  }

  setAttribute(name, value) {
    this.attributes = this.attributes.filter((attribute) => attribute.name !== name);
    this.attributes.push(new Attr(name, String(value)));
  }

  appendChild(node) {
    if (node instanceof Element) this.children.push(node);
    return node;
  }

  cloneNode() {
    return parseDocument(serialize(this));
  }
}

export function serialize(node) {
  if (node == null) return "";
  const escaped = (value) => value.replace(/&/g, "&amp;").replace(/"/g, "&quot;").replace(/</g, "&lt;");
  const attributes = node.attributes.map((a) => ` ${a.name}="${escaped(a.value)}"`).join("");
  return `<${node.tagName}${attributes}>${node.children.map(serialize).join("")}</${node.tagName}>`;
}

export function parseDocument(text) {
  const open = [];
  let root = null;
  for (const [, comment, close, name, attributes, empty] of text.matchAll(
    /<(?:([?!][^>]*)|(\/)?([\w:.-]+)((?:\s+[\w:.-]+\s*=\s*(?:"[^"]*"|'[^']*'))*)\s*(\/)?)>/g,
  )) {
    if (comment != null) continue;
    if (close) {
      open.pop();
      continue;
    }
    const element = new Element(name);
    for (const [, key, double, single] of (attributes ?? "").matchAll(/([\w:.-]+)\s*=\s*(?:"([^"]*)"|'([^']*)')/g))
      element.attributes.push(new Attr(key, decode(double ?? single)));
    open.at(-1)?.children.push(element);
    root ??= element;
    if (!empty) open.push(element);
  }
  return root;
}
