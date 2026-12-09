import {
  S3Client,
  PutObjectCommand,
  GetObjectCommand,
  DeleteObjectCommand,
  HeadObjectCommand,
  ListObjectsV2Command,
  NoSuchKey,
} from "@aws-sdk/client-s3";
import fs from "node:fs/promises";
import path from "node:path";
import { brotliDecompressSync } from "node:zlib";
import { contentTypeForFilename } from "./keys";
import { compressForStorage } from "./compress.server";

function requireEnv(name: string): string {
  const v = process.env[name];
  if (!v) throw new Error(`Missing required env var ${name}`);
  return v;
}

function getBucket(): string {
  return requireEnv("S3_BUCKET");
}

/**
 * Whether object storage (S3-compatible) is configured. When it isn't — e.g.
 * local development without S3 — uploads transparently fall back to the local
 * filesystem so features that store files (avatars, feed images, rideshare
 * licences, …) still work. In production, set the S3_* vars to use S3.
 */
export function s3Configured(): boolean {
  return Boolean(
    process.env.S3_BUCKET &&
      process.env.S3_ENDPOINT &&
      process.env.S3_ACCESS_KEY_ID &&
      process.env.S3_SECRET_ACCESS_KEY
  );
}

let warnedLocal = false;
function warnLocalOnce(): void {
  if (warnedLocal) return;
  warnedLocal = true;
  console.warn(
    `[storage] S3 is not configured — storing uploads on the local filesystem at ${LOCAL_ROOT}. ` +
      `Set S3_BUCKET / S3_ENDPOINT / S3_ACCESS_KEY_ID / S3_SECRET_ACCESS_KEY to use object storage.`
  );
}

// ─── Local filesystem backend ──────────────────────────────────────────────
const LOCAL_ROOT = path.resolve(process.env.LOCAL_STORAGE_DIR || ".uploads");

function localPath(key: string): string {
  // Keys look like "rideshare/licenses/abc.jpg"; keep the structure on disk
  // while preventing path traversal.
  const safe = key.replace(/\\/g, "/").replace(/\.\.+/g, "").replace(/^\/+/, "");
  const resolved = path.resolve(LOCAL_ROOT, safe);
  if (resolved !== LOCAL_ROOT && !resolved.startsWith(LOCAL_ROOT + path.sep)) {
    throw new Error("Invalid storage key");
  }
  return resolved;
}

/**
 * `encoding` is set only when the caller handed over bytes it had already
 * compressed (the asset sync does). The disk has no object metadata, so that
 * is recorded in a `<file>.enc` marker and handed back by `localGet`; without
 * it a Brotli body would be served as if it were the file.
 */
async function localPut(key: string, body: Buffer, encoding?: string): Promise<void> {
  warnLocalOnce();
  const file = localPath(key);
  await fs.mkdir(path.dirname(file), { recursive: true });
  await fs.writeFile(file, body);
  if (encoding === "br") await fs.writeFile(`${file}.enc`, "br");
  else await fs.rm(`${file}.enc`, { force: true });
}

async function localGet(
  key: string
): Promise<{ body: Buffer; contentType: string; contentEncoding?: string } | null> {
  try {
    const file = localPath(key);
    const body = await fs.readFile(file);
    const marker = await fs.readFile(`${file}.enc`, "utf8").catch(() => "");
    return {
      body,
      contentType: contentTypeForFilename(key),
      ...(marker.trim() === "br" ? { contentEncoding: "br" } : {}),
    };
  } catch (err) {
    if ((err as { code?: string })?.code === "ENOENT") return null;
    throw err;
  }
}

async function localDelete(key: string): Promise<void> {
  try {
    await fs.unlink(localPath(key));
  } catch (err) {
    if ((err as { code?: string })?.code !== "ENOENT") throw err;
  }
  await fs.rm(`${localPath(key)}.enc`, { force: true });
}

async function localExists(key: string): Promise<boolean> {
  try {
    await fs.stat(localPath(key));
    return true;
  } catch {
    return false;
  }
}

async function localListEntries(prefix: string, limit: number): Promise<ObjectEntry[]> {
  const keys = await localList(prefix, limit);
  const out: ObjectEntry[] = [];
  for (const key of keys) {
    try {
      const stat = await fs.stat(localPath(key));
      out.push({ key, lastModified: stat.mtime });
    } catch {
      // Gone between the listing and the stat: no time, so the entry carries none.
      out.push({ key, lastModified: null });
    }
  }
  return out;
}

async function localList(prefix: string, limit: number): Promise<string[]> {
  const root = localPath(prefix.endsWith("/") ? prefix : `${prefix}/`);
  try {
    const entries = await fs.readdir(root, { withFileTypes: true });
    return entries
      .filter((entry) => entry.isFile())
      .slice(0, limit)
      .map((entry) => `${prefix.replace(/\/?$/, "/")}${entry.name}`);
  } catch (err) {
    // A prefix nothing has been written under yet is an empty listing, not an
    // error — which is exactly the state a fresh local checkout is in.
    if ((err as { code?: string })?.code === "ENOENT") return [];
    throw err;
  }
}

// ─── S3 backend ──────────────────────────────────────────────────────────────
/**
 * The R2 dashboard's "S3 API" value includes the bucket
 * (…cloudflarestorage.com/rmh-media), but the SDK endpoint must be the bare
 * account host — it appends the bucket itself. Normalize to the origin so a
 * pasted-with-bucket value still works.
 */
function getEndpoint(): string {
  const raw = requireEnv("S3_ENDPOINT");
  try {
    return new URL(raw).origin;
  } catch {
    return raw; // malformed — let the SDK surface a clear error
  }
}

let client: S3Client | null = null;
function getClient(): S3Client {
  if (client) return client;
  client = new S3Client({
    endpoint: getEndpoint(),
    region: process.env.S3_REGION || "us-east-1",
    forcePathStyle: process.env.S3_FORCE_PATH_STYLE !== "false",
    credentials: {
      accessKeyId: requireEnv("S3_ACCESS_KEY_ID"),
      secretAccessKey: requireEnv("S3_SECRET_ACCESS_KEY"),
    },
  });
  return client;
}

/**
 * Write an object to storage.
 *
 * Every body goes through {@link compressForStorage} first, so "compress what
 * we upload" is a property of the storage layer rather than a rule each of the
 * ~20 call sites has to remember. That pass is lossless, format-preserving and
 * never returns something larger than it was given, so it is safe here where it
 * would not be safe to apply per-caller. See `lib/storage/compress.server.ts`
 * for what it will and won't touch.
 *
 * An explicit `contentEncoding` means the caller has already compressed the
 * body itself; that path is passed straight through untouched, because
 * double-encoding would produce an object no browser can read.
 */
export async function putObject(
  key: string,
  body: Buffer,
  contentType: string,
  contentEncoding?: string
): Promise<void> {
  let out = body;
  let encoding = contentEncoding;

  if (!contentEncoding) {
    const compressed = await compressForStorage(body, contentType);
    out = compressed.body;
    encoding = compressed.contentEncoding;
  }

  // The local FS backend can't persist metadata; readers fall back to sniffing.
  // Brotli'd bodies would therefore be unreadable on disk, so the local path
  // stores what it was handed.
  if (!s3Configured()) return localPut(key, encoding === "br" ? body : out, contentEncoding);

  await getClient().send(
    new PutObjectCommand({
      Bucket: getBucket(),
      Key: key,
      Body: out,
      ContentType: contentType,
      ...(encoding ? { ContentEncoding: encoding } : {}),
    })
  );
}

/**
 * Read an object, **decoded**.
 *
 * `putObject` Brotli-compresses text-shaped bodies (SVG, JSON, XML, plain text)
 * and records `ContentEncoding: br` on the object. Reading one back therefore
 * yields compressed bytes, and a caller that hands those to a `Response`
 * without the matching `Content-Encoding` header serves a broken file — an SVG
 * that renders as nothing, a JSON body that will not parse. Worse, a caller
 * that feeds them to `sharp` (the album asset route resizes on demand) throws
 * on input it cannot identify.
 *
 * Every one of the call sites did exactly that: not one forwarded the header.
 * So the encoding is undone here rather than being a rule each route has to
 * remember, on the same principle as compressing inside `putObject` — the
 * storage layer's compression should be invisible to everyone above it.
 *
 * That trades a little egress: forwarding `br` to a browser that accepts it
 * would be smaller on the wire than re-sending the decoded bytes. Nothing was
 * collecting that saving anyway (no route sent the header), and
 * correct-by-default is the right way round for a function whose failure mode
 * is silent corruption. {@link getObjectEncoded} is there for a route that
 * wants to opt back in deliberately.
 */
export async function getObject(
  key: string
): Promise<{ body: Buffer; contentType: string } | null> {
  const stored = await getObjectEncoded(key);
  if (!stored) return null;
  if (stored.contentEncoding !== "br") {
    return { body: stored.body, contentType: stored.contentType };
  }
  try {
    return { body: brotliDecompressSync(stored.body), contentType: stored.contentType };
  } catch {
    // An object labelled `br` that will not inflate is corrupt either way;
    // returning the raw bytes at least lets a caller see something.
    return { body: stored.body, contentType: stored.contentType };
  }
}

/**
 * Read an object exactly as stored, including its `contentEncoding`.
 *
 * For a caller that will forward `Content-Encoding` to the client and wants the
 * wire saving. If you are not setting that header, use {@link getObject}.
 */
export async function getObjectEncoded(
  key: string
): Promise<{ body: Buffer; contentType: string; contentEncoding?: string | undefined } | null> {
  if (!s3Configured()) return localGet(key);
  try {
    const res = await getClient().send(
      new GetObjectCommand({ Bucket: getBucket(), Key: key })
    );
    const bytes = await (res.Body as {
      transformToByteArray: () => Promise<Uint8Array>;
    }).transformToByteArray();
    return {
      body: Buffer.from(bytes),
      contentType: res.ContentType || "application/octet-stream",
      contentEncoding: res.ContentEncoding,
    };
  } catch (err) {
    if (err instanceof NoSuchKey || (err as { name?: string })?.name === "NoSuchKey") {
      return null;
    }
    throw err;
  }
}

export interface ObjectRange {
  body: Buffer;
  contentType: string;
  /** Byte offset of the first byte returned. */
  start: number;
  /** Byte offset of the last byte returned, inclusive. */
  end: number;
  /** Size of the whole object, from `Content-Range`. */
  total: number;
}

/**
 * Read a byte range of an object.
 *
 * The alternative — fetch the whole object and slice it — is what the audio
 * stream route was doing, and it costs a full object GET plus the whole file
 * resident in memory for every request, including a `Range: bytes=0-1`. That is
 * an egress and memory amplifier: the response is two bytes and the work behind
 * it is fifty megabytes, repeatable as fast as a caller can ask.
 *
 * Returns null if the object is missing, if the range is unsatisfiable, or if
 * the object is Brotli-encoded — a range of compressed bytes is meaningless to
 * a caller that asked for a range of the file, so those fall back to
 * {@link getObject}, which decodes.
 */
export async function getObjectRange(
  key: string,
  start: number,
  end: number
): Promise<ObjectRange | null> {
  if (!Number.isFinite(start) || !Number.isFinite(end) || start < 0 || end < start) {
    return null;
  }

  if (!s3Configured()) {
    const stored = await localGet(key);
    if (!stored) return null;
    const total = stored.body.length;
    if (start >= total) return null;
    const last = Math.min(end, total - 1);
    return {
      body: stored.body.subarray(start, last + 1),
      contentType: stored.contentType,
      start,
      end: last,
      total,
    };
  }

  try {
    const res = await getClient().send(
      new GetObjectCommand({
        Bucket: getBucket(),
        Key: key,
        Range: `bytes=${start}-${end}`,
      })
    );
    if (res.ContentEncoding === "br") return null;

    const bytes = await (res.Body as {
      transformToByteArray: () => Promise<Uint8Array>;
    }).transformToByteArray();

    // `Content-Range: bytes <start>-<end>/<total>` is the authority on what the
    // store actually returned — it clamps an over-long end for us.
    const parsed = /bytes (\d+)-(\d+)\/(\d+)/.exec(res.ContentRange ?? "");
    const body = Buffer.from(bytes);
    return {
      body,
      contentType: res.ContentType || contentTypeForFilename(key),
      start: parsed ? Number(parsed[1]) : start,
      end: parsed ? Number(parsed[2]) : start + body.length - 1,
      total: parsed ? Number(parsed[3]) : body.length,
    };
  } catch (err) {
    const name = (err as { name?: string })?.name;
    if (err instanceof NoSuchKey || name === "NoSuchKey") return null;
    // 416 from the store — the caller asked past the end of the object.
    if (name === "InvalidRange") return null;
    throw err;
  }
}

/** A byte range of an object: `start` to `end` inclusive (`end` omitted = to the end), or the last `suffix` bytes. */
export type ByteRange = { start: number; end?: number } | { suffix: number };

export interface ObjectStream {
  /** The bytes, read from the store as the consumer pulls them (never buffered whole). */
  body: ReadableStream<Uint8Array>;
  contentType: string;
  /** Length of `body` in bytes. */
  contentLength: number;
  /** Present when a range was asked for: what the store actually returned. */
  range?: { start: number; end: number; total: number };
}

/**
 * Stream an object (or a byte range of it) instead of buffering it.
 *
 * {@link getObject} holds the whole object in memory, twice, until the response
 * has been written to the client's socket. For a public route serving books or
 * videos that is a memory amplifier: a handful of slow readers of a large object
 * pin hundreds of megabytes. This reads from the store only as fast as the
 * consumer pulls.
 *
 * Returns null if the object is missing, if a requested range cannot be
 * satisfied, or if the object is Brotli-encoded (those fall back to
 * {@link getObject}, which decodes).
 */
export async function getObjectStream(key: string, range?: ByteRange): Promise<ObjectStream | null> {
  if (range && "start" in range && (!Number.isFinite(range.start) || range.start < 0)) return null;
  if (range && "end" in range && range.end !== undefined && (!Number.isFinite(range.end) || range.end < range.start)) {
    return null;
  }
  if (range && "suffix" in range && (!Number.isFinite(range.suffix) || range.suffix <= 0)) return null;

  if (!s3Configured()) {
    const stored = await localGet(key);
    if (!stored || stored.contentEncoding === "br") return null;
    const total = stored.body.length;
    let start = 0;
    let end = total - 1;
    if (range) {
      if ("suffix" in range) start = Math.max(0, total - range.suffix);
      else {
        start = range.start;
        end = Math.min(range.end ?? total - 1, total - 1);
      }
      if (start >= total) return null;
    }
    const bytes = stored.body.subarray(start, end + 1);
    return {
      body: new ReadableStream<Uint8Array>({
        start(controller) {
          controller.enqueue(new Uint8Array(bytes));
          controller.close();
        },
      }),
      contentType: stored.contentType,
      contentLength: bytes.length,
      ...(range ? { range: { start, end, total } } : {}),
    };
  }

  const rangeHeader = range
    ? "suffix" in range
      ? `bytes=-${range.suffix}`
      : `bytes=${range.start}-${range.end ?? ""}`
    : undefined;
  try {
    const res = await getClient().send(
      new GetObjectCommand({ Bucket: getBucket(), Key: key, ...(rangeHeader ? { Range: rangeHeader } : {}) })
    );
    const sdkBody = res.Body as
      | { transformToWebStream: () => ReadableStream<Uint8Array>; destroy?: () => void }
      | undefined;
    if (!sdkBody) return null;
    if (res.ContentEncoding === "br" || typeof res.ContentLength !== "number") {
      sdkBody.destroy?.();
      return null;
    }
    let returned: ObjectStream["range"];
    if (range) {
      const parsed = /bytes (\d+)-(\d+)\/(\d+)/.exec(res.ContentRange ?? "");
      returned = parsed
        ? { start: Number(parsed[1]), end: Number(parsed[2]), total: Number(parsed[3]) }
        : { start: 0, end: res.ContentLength - 1, total: res.ContentLength };
    }
    return {
      body: sdkBody.transformToWebStream(),
      contentType: res.ContentType || contentTypeForFilename(key),
      contentLength: res.ContentLength,
      ...(returned ? { range: returned } : {}),
    };
  } catch (err) {
    const name = (err as { name?: string })?.name;
    if (err instanceof NoSuchKey || name === "NoSuchKey") return null;
    if (name === "InvalidRange") return null;
    throw err;
  }
}

/** Size of an object without transferring it. Null when it does not exist. */
export async function getObjectSize(key: string): Promise<number | null> {
  if (!s3Configured()) {
    const stored = await localGet(key);
    return stored ? stored.body.length : null;
  }
  try {
    const res = await getClient().send(
      new HeadObjectCommand({ Bucket: getBucket(), Key: key })
    );
    return typeof res.ContentLength === "number" ? res.ContentLength : null;
  } catch {
    return null;
  }
}

export async function deleteObject(key: string): Promise<void> {
  if (!s3Configured()) return localDelete(key);
  await getClient().send(
    new DeleteObjectCommand({ Bucket: getBucket(), Key: key })
  );
}

/**
 * Every key under a prefix.
 *
 * For operational reads — the orphan scan in `features/slice-it/engine/ops.server.ts`
 * compares storage keys against database rows and needs no object bodies at
 * all. **Bounded**, and the bound is not a nicety: a bucket with a million
 * objects under one prefix would otherwise page forever inside a request.
 * A caller that hits `limit` is seeing a truncated listing and must treat the
 * result as "at least these", never as "exactly these" — which is why nothing
 * downstream is allowed to delete from it.
 */
export async function listObjects(prefix: string, limit = 5000): Promise<string[]> {
  if (!s3Configured()) return localList(prefix, limit);

  const keys: string[] = [];
  let token: string | undefined;
  do {
    const page = await getClient().send(
      new ListObjectsV2Command({
        Bucket: getBucket(),
        Prefix: prefix,
        ContinuationToken: token,
        MaxKeys: Math.min(1000, limit - keys.length),
      })
    );
    for (const object of page.Contents ?? []) {
      if (object.Key) keys.push(object.Key);
    }
    token = page.IsTruncated ? page.NextContinuationToken : undefined;
  } while (token && keys.length < limit);
  return keys;
}

/** An object's key and the time storage last modified it (null when storage gave none). */
export interface ObjectEntry {
  key: string;
  lastModified: Date | null;
}

/**
 * {@link listObjects} with each object's last-modified time (S3's `LastModified`; the local
 * fallback uses the file's modification time). Bounded by `limit` the same way, and the same
 * rule holds: a caller that reaches `limit` has seen a truncated listing, so anything it
 * deletes it must first prove unreferenced some other way. An entry storage gave no time
 * for has `lastModified: null`; callers that decide by age skip it.
 */
export async function listObjectEntries(prefix: string, limit = 5000): Promise<ObjectEntry[]> {
  if (!s3Configured()) return localListEntries(prefix, limit);

  const entries: ObjectEntry[] = [];
  let token: string | undefined;
  do {
    const page = await getClient().send(
      new ListObjectsV2Command({
        Bucket: getBucket(),
        Prefix: prefix,
        ContinuationToken: token,
        MaxKeys: Math.min(1000, limit - entries.length),
      })
    );
    for (const object of page.Contents ?? []) {
      if (object.Key) entries.push({ key: object.Key, lastModified: object.LastModified ?? null });
    }
    token = page.IsTruncated ? page.NextContinuationToken : undefined;
  } while (token && entries.length < limit);
  return entries;
}

export async function objectExists(key: string): Promise<boolean> {
  if (!s3Configured()) return localExists(key);
  try {
    await getClient().send(
      new HeadObjectCommand({ Bucket: getBucket(), Key: key })
    );
    return true;
  } catch {
    return false;
  }
}

/**
 * Write bytes exactly as given (no storage-side compression) with a Content-MD5 the store checks on receipt, then
 * HEAD the object: true only when the stored size and the single-part ETag (the body's MD5) match. Used where a
 * caller deletes its own copy once the object is proven (the RMexcHange research archive). S3 only: the local
 * fallback has no ETag to compare, so it throws rather than report an unproven write as verified.
 */
export async function putObjectVerified(
  key: string,
  body: Buffer,
  contentType: string,
  md5Hex: string
): Promise<boolean> {
  if (!s3Configured()) throw new Error("putObjectVerified needs object storage (S3_*)");
  await getClient().send(
    new PutObjectCommand({
      Bucket: getBucket(),
      Key: key,
      Body: body,
      ContentType: contentType,
      ContentMD5: Buffer.from(md5Hex, "hex").toString("base64"),
    })
  );
  const head = await getClient().send(new HeadObjectCommand({ Bucket: getBucket(), Key: key }));
  return head.ContentLength === body.length && head.ETag?.replace(/"/g, "").toLowerCase() === md5Hex;
}

export { getBucket };
