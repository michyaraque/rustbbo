export class Bitmap {
  constructor(width, height, transparent = true, fill = 0xffffffff) {
    this.width = Math.max(1, Math.trunc(width));
    this.height = Math.max(1, Math.trunc(height));
    this.pixels = new Uint32Array(this.width * this.height).fill(fill >>> 0);
    this.drawn = [];
  }

  get rect() {
    return { x: 0, y: 0, width: this.width, height: this.height };
  }

  lock() {}
  unlock() {}
  dispose() {}

  clone() {
    const copy = new Bitmap(this.width, this.height);
    copy.pixels.set(this.pixels);
    return copy;
  }

  inside(x, y) {
    return !(x < 0 || y < 0 || x >= this.width || y >= this.height);
  }

  getPixel32(x, y) {
    return this.inside(x, y) ? (this.pixels[y * this.width + x] ?? 0) : 0;
  }

  setPixel32(x, y, color) {
    if (this.inside(x, y)) this.pixels[y * this.width + x] = color >>> 0;
  }

  fillRect(rect, color) {
    this.drawn.push({ fill: color >>> 0, x: rect.x | 0, y: rect.y | 0, w: rect.width });
    const [left, top] = [Math.max(0, rect.x | 0), Math.max(0, rect.y | 0)];
    const right = Math.min(this.width, Math.ceil(rect.x + rect.width));
    const bottom = Math.min(this.height, Math.ceil(rect.y + rect.height));
    for (let y = top; y < bottom; y++) this.pixels.fill(color >>> 0, y * this.width + left, y * this.width + Math.max(left, right));
  }

  copyPixels(source, rect, point, mask, maskPoint, merge = false) {
    this.drawn.push({ name: source.name, x: point.x | 0, y: point.y | 0, alpha: 1 });
    for (let y = 0; y < source.height; y++)
      for (let x = 0; x < source.width; x++) {
        const color = source.getPixel32(x, y);
        if (!merge || color >>> 24 > 0) this.setPixel32((point.x | 0) + x, (point.y | 0) + y, color);
      }
  }

  draw(source, matrix, transform) {
    this.drawn.push({ name: source.name, x: matrix.tx | 0, y: matrix.ty | 0, alpha: transform?.alphaMultiplier ?? 1 });
  }

  flipped(horizontal, vertical) {
    const copy = new Bitmap(this.width, this.height, true, 0);
    for (let y = 0; y < this.height; y++)
      for (let x = 0; x < this.width; x++)
        copy.setPixel32(x, y, this.getPixel32(horizontal ? this.width - 1 - x : x, vertical ? this.height - 1 - y : y));
    return copy;
  }
}

export class BitmapAsset {
  constructor(content = null) {
    this.content = content;
  }

  setUnknownContent(content) {
    this.content = content;
  }
}

export const flips = {
  getFlipHBitmapData: (bitmap) => bitmap.flipped(true, false),
  getFlipVBitmapData: (bitmap) => bitmap.flipped(false, true),
  getFlipHVBitmapData: (bitmap) => bitmap.flipped(true, true),
};

export class AssetCollection {
  constructor(document) {
    this.assets = new Map();
    for (const [name, asset] of Object.entries(document.assets)) {
      const { w, h } = document.spritesheet.frames[asset.source ?? name].frame;
      const bitmap = new Bitmap(w, h, true, 0xff336699);
      bitmap.name = name;
      this.assets.set(name, this.graphic(name, bitmap, asset.flipH === true && asset.source != null, -asset.x, -asset.y));
    }
  }

  graphic(name, bitmap, flipH, x, y) {
    return {
      assetName: name, libraryAssetName: name, flipH, flipV: false, nativeTexture: null, usesPalette: false,
      width: bitmap.width, height: bitmap.height, asset: new BitmapAsset(bitmap),
      offsetX: flipH ? -(bitmap.width + x) : x, offsetY: y,
    };
  }

  addAsset(name, bitmap, override, x = 0, y = 0) {
    bitmap.name = name;
    this.assets.set(name, this.graphic(name, bitmap, false, x, y));
    return true;
  }

  getAsset(name) {
    return this.assets.get(name) ?? null;
  }

  disposeAsset(name) {
    this.assets.delete(name);
  }

  addReference() {}
  removeReference() {}
}
