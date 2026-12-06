declare module "qrcode" {
  export function toDataURL(text: string, options?: { width?: number; margin?: number }): Promise<string>;

  export function toString(
    text: string,
    options?: {
      type?: "svg";
      width?: number;
      margin?: number;
      color?: { dark: string; light: string };
    },
    cb?: (err: Error | null, str: string) => void
  ): Promise<string>;

  export function toCanvas(
    canvas: HTMLCanvasElement,
    text: string,
    options?: {
      width?: number;
      margin?: number;
      color?: { dark: string; light: string };
    },
    cb?: (err: Error | null) => void
  ): Promise<void>;
}
