// Where the real objects stand up close (ADR 0074, ADR 0101): the level of
// detail leaves its reduced objects out there. Once every model of the
// place is there, it leaves out all of them in the square whose objects
// were read, as the game does in the cells it has loaded; until then only
// where a real object already stands, so that nothing goes bare while the
// models arrive. Outside that square it stays.

import type { AreaLayer } from "./area-layer";

/** How far beyond the area the texture reaches, in game units: objects there overhang. */
const PAD = 1024;
/** About how many game units one texel covers (some 20 cm). */
const TEXEL = 16;
/** The texture's largest side. */
const LARGEST = 2048;
/** The heights the texture tells apart, in game units. */
const RANGE: [number, number] = [-60000, 120000];

/** The heights of the real objects, for the level of detail to leave room for. */
export interface RealTopsView {
  /** A depth texture: 1 where nothing is, nearer the higher an object reaches. */
  texture: WebGLTexture;
  /** West, south, east, north, in game units. */
  rect: [number, number, number, number];
  /** The lowest and highest height the depth spans, in game units. */
  range: [number, number];
  /**
   * The square whose objects were read (west, south, east, north, in game
   * units), once all their models are there: no reduced object is drawn
   * in it. Null while models are still on their way.
   */
  cleared: [number, number, number, number] | null;
}

/** The square of `area` whose objects were read, once `progress` is complete. */
export function clearedSquare(
  area: { centre: [number, number]; radius: number },
  progress: { done: number; total: number },
): [number, number, number, number] | null {
  if (progress.done < progress.total) {
    return null;
  }
  const [x, y] = area.centre;
  const { radius } = area;
  return [x - radius, y - radius, x + radius, y + radius];
}

/** Keeps the texture of {@link RealTopsView} up to date with an {@link AreaLayer}. */
export class RealTops {
  private texture: WebGLTexture | null = null;
  private readonly frame: WebGLFramebuffer;
  private side = [0, 0];
  private key = "";
  private cleared: [number, number, number, number] | null = null;

  private readonly gl: WebGL2RenderingContext;

  constructor(gl: WebGL2RenderingContext) {
    this.gl = gl;
    this.frame = gl.createFramebuffer();
  }

  /**
   * The heights of what `layer` draws now, drawn anew when that has changed.
   * A square read with nothing in it (a mod removed everything there) is
   * cleared all the same: the game draws no level of detail in loaded cells.
   */
  update(
    layer: Pick<AreaLayer, "area" | "version" | "progress" | "drawTops">,
  ): RealTopsView | null {
    const area = layer.area;
    if (area === null) {
      return null;
    }
    const [x, y] = area.centre;
    const reach = area.radius + PAD;
    const rect: [number, number, number, number] = [x - reach, y - reach, x + reach, y + reach];
    const key = `${layer.version} ${rect.join(" ")}`;
    if (key !== this.key || this.texture === null) {
      if (!this.render(layer, rect)) {
        return null;
      }
      this.key = key;
      // A model arriving changes the layer's version.
      this.cleared = clearedSquare(area, layer.progress);
    }
    return this.texture === null
      ? null
      : { texture: this.texture, rect, range: RANGE, cleared: this.cleared };
  }

  private render(
    layer: Pick<AreaLayer, "drawTops">,
    rect: [number, number, number, number],
  ): boolean {
    const { gl } = this;
    const most = Math.min(LARGEST, gl.getParameter(gl.MAX_TEXTURE_SIZE) as number);
    const side = Math.max(256, Math.min(most, Math.ceil((rect[2] - rect[0]) / TEXEL)));
    if (this.texture === null || this.side[0] !== side) {
      if (this.texture !== null) {
        gl.deleteTexture(this.texture);
      }
      const made = gl.createTexture();
      gl.bindTexture(gl.TEXTURE_2D, made);
      gl.texStorage2D(gl.TEXTURE_2D, 1, gl.DEPTH_COMPONENT32F, side, side);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
      gl.bindFramebuffer(gl.FRAMEBUFFER, this.frame);
      gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.DEPTH_ATTACHMENT, gl.TEXTURE_2D, made, 0);
      gl.bindFramebuffer(gl.FRAMEBUFFER, null);
      this.texture = made;
      this.side = [side, side];
    }
    const viewport = gl.getParameter(gl.VIEWPORT) as Int32Array;
    gl.bindFramebuffer(gl.FRAMEBUFFER, this.frame);
    if (gl.checkFramebufferStatus(gl.FRAMEBUFFER) !== gl.FRAMEBUFFER_COMPLETE) {
      gl.bindFramebuffer(gl.FRAMEBUFFER, null);
      return false;
    }
    gl.viewport(0, 0, side, side);
    gl.enable(gl.DEPTH_TEST);
    gl.depthMask(true);
    gl.clearDepth(1);
    gl.clear(gl.DEPTH_BUFFER_BIT);
    layer.drawTops(rect, RANGE);
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    gl.viewport(viewport[0] ?? 0, viewport[1] ?? 0, viewport[2] ?? 0, viewport[3] ?? 0);
    return true;
  }

  /** Frees the texture; the object is not used again. */
  dispose() {
    this.gl.deleteFramebuffer(this.frame);
    if (this.texture !== null) {
      this.gl.deleteTexture(this.texture);
    }
    this.texture = null;
  }
}
