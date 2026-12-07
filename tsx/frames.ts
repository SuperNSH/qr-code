export interface Frame {
  width: number;
  height: number;
  luma: Uint8Array;
}

export interface FrameSource {
  nextFrame(): Promise<Frame>;
  cancel(): void;
}
