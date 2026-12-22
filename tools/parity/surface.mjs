export class Surface {
  constructor(width, height) {
    this.width = Math.max(1, Math.round(width));
    this.height = Math.max(1, Math.round(height));
    this.codes = new Uint32Array(this.width * this.height);
    this.tints = new Uint32Array(this.width * this.height);
    this.source = this;
  }

  static asset(index, [width, height], holed) {
    const surface = new Surface(width, height);
    for (let y = 0; y < height; y++)
      for (let x = 0; x < width; x++)
        surface.put(x, y, holed && (x + y) % 3 === 0 ? 0 : ((index + 1) << 16) | (y << 8) | x, 0xffffff);
    return surface;
  }

  get texture() {
    return this;
  }

  destroy() {
    this.source = null;
  }

  dispose() {}

  put(x, y, code, tint) {
    if (x < 0 || y < 0 || x >= this.width || y >= this.height || code === 0) return;
    this.codes[y * this.width + x] = code;
    this.tints[y * this.width + x] = tint;
  }

  flipped() {
    const copy = new Surface(this.width, this.height);
    for (let y = 0; y < this.height; y++)
      for (let x = 0; x < this.width; x++) copy.put(x, y, this.codes[y * this.width + this.width - 1 - x], 0xffffff);
    return copy;
  }

  rows() {
    return Array.from({ length: this.height }, (_, y) => {
      let hash = 0x811c9dc5;
      for (let x = 0; x < this.width; x++)
        for (const value of [this.codes[y * this.width + x], this.tints[y * this.width + x]]) hash = Math.imul(hash ^ value, 0x01000193) >>> 0;
      return hash;
    });
  }
}

const WHITE = Surface.asset(0xfffe, [1, 1], false);

class Node {
  constructor() {
    this.position = { x: 0, y: 0, set(x, y) { this.x = x; this.y = y; } };
    this.scale = { x: 1, y: 1, set(x, y) { this.x = x; this.y = y; } };
    this.children = [];
  }
  addChild(child) {
    this.children.push(child);
  }
  destroy() {}
  bounds() {
    return this.children.map((child) => child.bounds()).reduce((a, b) => [Math.min(a[0], b[0]), Math.max(a[1], b[1])]);
  }
  get height() {
    const [top, bottom] = this.bounds();
    return bottom - top;
  }
  paint(target, left, top) {
    for (const child of this.children) child.paint(target, left + this.position.x, top + this.position.y);
  }
}

class Sprite extends Node {
  constructor(texture) {
    super();
    Object.assign(this, { texture, tint: 0xffffff, size: [texture.width, texture.height] });
  }
  set width(value) {
    this.size[0] = value;
  }
  set height(value) {
    this.size[1] = value;
  }
  get height() {
    return this.size[1];
  }
  bounds() {
    return [this.position.y, this.position.y + this.size[1]];
  }
  paint(target, left, top) {
    const { texture, size: [width, height], scale } = this;
    const [originX, originY] = [left + this.position.x - (scale.x < 0 ? width : 0), top + this.position.y - (scale.y < 0 ? height : 0)];
    for (let y = 0; y < height; y++)
      for (let x = 0; x < width; x++) {
        const at = this.sample(scale.x < 0 ? width - 1 - x : x, scale.y < 0 ? height - 1 - y : y);
        const tint = this.tint === 0xffffff ? texture.tints[at] : this.tint;
        target.put(originX + x, originY + y, texture === WHITE ? 0xffffffff : texture.codes[at], tint);
      }
  }
  sample(x, y) {
    return this.texture === WHITE ? 0 : y * this.texture.width + x;
  }
}

class TilingSprite extends Sprite {
  constructor({ texture, width, height }) {
    super(texture);
    this.size = [width, height];
    this.tilePosition = { x: 0, y: 0, set(x, y) { this.x = x; this.y = y; } };
  }
  sample(x, y) {
    const wrap = (value, size) => ((value % size) + size) % size;
    return wrap(y - this.tilePosition.y, this.texture.height) * this.texture.width + wrap(x - this.tilePosition.x, this.texture.width);
  }
}

const render = (target, node) => {
  node.paint(target, 0, 0);
  return true;
};

export const pixi = {
  Texture: { WHITE, EMPTY: new Surface(1, 1) },
  RenderTexture: Surface,
  BitmapData: Surface,
  Sprite,
  Container: Node,
  TilingSpriteExport: TilingSprite,
  createNearestRenderTexture: (width, height) => new Surface(width, height),
  renderContainerToTexture: render,
  clearRenderTexture: (target) => {
    target.codes.fill(0);
    target.tints.fill(0);
    return true;
  },
  fillRenderTexture: (target, color, alpha = 1) => {
    target.codes.fill(alpha === 0 ? 0 : 0xffffffff);
    target.tints.fill(alpha === 0 ? 0 : color);
    return true;
  },
  drawTextureToRenderTexture: (target, texture, x, y) => {
    const sprite = new Sprite(texture);
    sprite.position.set(x, y);
    return render(target, sprite);
  },
  getRendererContextGeneration: () => 0,
  Rasterizer: { getFlipHBitmapData: (surface) => surface.flipped() },
};
