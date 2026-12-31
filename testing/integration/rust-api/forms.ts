/** A multipart body and a picture for the cases of uploads. A body that begins `latin1:` is sent byte for byte. */
import { crc32, deflateSync } from "node:zlib";

const BOUNDARY = "rust-case-boundary";

export const FORM = {
  "content-type": `multipart/form-data; boundary=${BOUNDARY}`,
};

/** A grey PNG of this size. */
export function png(width: number, height: number): Buffer {
  const chunk = (name: string, data: Buffer) => {
    const inside = Buffer.concat([Buffer.from(name), data]);
    const [length, check] = [Buffer.alloc(4), Buffer.alloc(4)];
    length.writeUInt32BE(data.length);
    check.writeUInt32BE(crc32(inside));
    return Buffer.concat([length, inside, check]);
  };
  const head = Buffer.alloc(13);
  head.writeUInt32BE(width, 0);
  head.writeUInt32BE(height, 4);
  head.set([8, 0, 0, 0, 0], 8);
  const pixels = Buffer.alloc(height * (width + 1), 128);
  for (let row = 0; row < height; row++) pixels[row * (width + 1)] = 0;
  return Buffer.concat([
    Buffer.from("89504e470d0a1a0a", "hex"),
    chunk("IHDR", head),
    chunk("IDAT", deflateSync(pixels)),
    chunk("IEND", Buffer.alloc(0)),
  ]);
}

/** The body of a form: a text is a field, bytes are a file. */
export function form(fields: Record<string, string | Buffer>): string {
  const parts = Object.entries(fields).map(([name, value]) => {
    const file = typeof value === "string" ? "" : '; filename="a.png"';
    const data =
      typeof value === "string"
        ? Buffer.from(value).toString("latin1")
        : value.toString("latin1");
    return `--${BOUNDARY}\r\nContent-Disposition: form-data; name="${name}"${file}\r\n\r\n${data}\r\n`;
  });
  return `latin1:${parts.join("")}--${BOUNDARY}--\r\n`;
}
