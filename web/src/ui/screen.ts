// The game screen: a canvas at the console's resolution, scaled with crisp pixels
// (square ones, but for a PlayStation, whose every picture fills a 4:3 television).

import { SCREEN_HEIGHT, SCREEN_WIDTH } from "../types";

export class Screen {
  readonly element: HTMLCanvasElement;
  private context: CanvasRenderingContext2D;
  private image: ImageData;
  private integerScale = false;
  /** The shape the picture is shown in, width over height; null for square pixels. */
  private shape: number | null = null;

  constructor() {
    this.element = document.createElement("canvas");
    this.element.className = "screen";
    const context = this.element.getContext("2d", { alpha: false });
    if (!context) throw new Error("2D canvas not supported");
    this.context = context;
    this.image = context.createImageData(SCREEN_WIDTH, SCREEN_HEIGHT);
    this.setSize(SCREEN_WIDTH, SCREEN_HEIGHT);
    new ResizeObserver(() => this.fit()).observe(this.element.parentElement ?? document.body);
  }

  get width(): number {
    return this.element.width;
  }

  get height(): number {
    return this.element.height;
  }

  /** Width over height, as shown. */
  get aspect(): number {
    return this.shape ?? this.width / this.height;
  }

  /**
   * The console's resolution (240×160 for the Advance, 160×144 for the Game Boy),
   * and the shape it is shown in when its pixels are not square.
   */
  setSize(width: number, height: number, shape: number | null = null) {
    if (this.element.width === width && this.element.height === height && this.shape === shape) return;
    this.shape = shape;
    this.element.width = width;
    this.element.height = height;
    this.image = this.context.createImageData(width, height);
    this.context.fillStyle = "#000";
    this.context.fillRect(0, 0, width, height);
    this.fit();
  }

  draw(pixels: ArrayBuffer) {
    if (pixels.byteLength !== this.image.data.byteLength) return;
    this.image.data.set(new Uint8ClampedArray(pixels));
    this.context.putImageData(this.image, 0, 0);
  }

  setIntegerScale(on: boolean) {
    this.integerScale = on;
    this.fit();
  }

  /** Sizes the canvas to its container, keeping the console's aspect ratio. */
  fit() {
    const parent = this.element.parentElement;
    if (!parent) return;
    // A column of partners' screens beside this one takes its share of the width.
    const side = parent.querySelector<HTMLElement>(".side-screens");
    const sideWidth = side && !side.classList.contains("hidden") ? side.offsetWidth + 8 : 0;
    const { clientHeight: h } = parent;
    const w = parent.clientWidth - sideWidth;
    // In rows of the picture: a whole scale repeats each of them equally often.
    const width = this.height * this.aspect;
    let scale = Math.min(w / width, h / this.height);
    if (this.integerScale) scale = Math.max(1, Math.floor(scale));
    this.element.style.width = `${Math.floor(width * scale)}px`;
    this.element.style.height = `${Math.floor(this.height * scale)}px`;
  }

  /** Current frame as a PNG blob, for screenshots. */
  toBlob(): Promise<Blob | null> {
    return new Promise((resolve) => this.element.toBlob(resolve, "image/png"));
  }
}
