/**
 * A small S3 client: the seven calls the site makes to its bucket (R2 in production, MinIO or any other S3 store
 * elsewhere), over Node's own `http`. `./s3.server.ts` is what application code uses; the asset sync that runs in CI
 * (`scripts/sync-static-assets-to-r2.mjs`) uses this directly, so keep it to syntax Node can strip.
 *
 * Not built on `fetch`: that decodes a body by its `Content-Encoding`, and objects here are stored Brotli'd and must
 * come back as the bytes that were stored.
 */
import { createHash, createHmac } from 'node:crypto';
import http from 'node:http';
import https from 'node:https';

export interface S3Options {
  /** The account's origin, without the bucket. */
  endpoint: string;
  region: string;
  bucket: string;
  /** `endpoint/bucket/key` instead of `bucket.endpoint/key`. */
  pathStyle: boolean;
  accessKeyId: string;
  secretAccessKey: string;
}

/** The store refused the request. `name` is its error code (`NoSuchKey`, `InvalidRange`, …). */
export class S3Error extends Error {
  readonly status: number;
  constructor(code: string, message: string, status: number) {
    super(message || code);
    this.name = code;
    this.status = status;
  }
}

export interface S3Object {
  key: string;
  size: number;
  /** Without its quotes. */
  etag: string;
  lastModified: Date | null;
}

type Headers = Record<string, string>;
interface Call {
  method: string;
  key?: string;
  query?: Record<string, string>;
  headers?: Headers;
  body?: Buffer | string;
}

const sha256 = (data: Buffer | string) => createHash('sha256').update(data).digest('hex');
const hmac = (key: Buffer | string, data: string) => createHmac('sha256', key).update(data).digest();

/** RFC 3986, the encoding a signature is computed over: `encodeURIComponent` leaves these five alone. */
const encode = (value: string) =>
  encodeURIComponent(value).replace(/[!'()*]/g, (c) => `%${c.charCodeAt(0).toString(16).toUpperCase()}`);

/** The headers of a request with its AWS Signature Version 4. `path` and `query` are already encoded. */
export function signV4(
  outgoing: { method: string; path: string; query: string; headers: Headers; body?: Buffer | string },
  { region, accessKeyId, secretAccessKey }: Pick<S3Options, 'region' | 'accessKeyId' | 'secretAccessKey'>,
  now = new Date(),
): Headers {
  const time = now.toISOString().replace(/[:-]|\.\d{3}/g, '');
  const scope = `${time.slice(0, 8)}/${region}/s3/aws4_request`;
  const payload = sha256(outgoing.body ?? '');
  const headers: Headers = { ...outgoing.headers, 'x-amz-content-sha256': payload, 'x-amz-date': time };
  const names = Object.keys(headers).sort();
  const canonical = [
    outgoing.method,
    outgoing.path,
    outgoing.query,
    ...names.map((name) => `${name}:${headers[name]!.trim().replace(/ +/g, ' ')}`),
    '',
    names.join(';'),
    payload,
  ].join('\n');
  const key = [region, 's3', 'aws4_request'].reduce<Buffer>(
    hmac,
    hmac(`AWS4${secretAccessKey}`, time.slice(0, 8)),
  );
  const signature = hmac(key, `AWS4-HMAC-SHA256\n${time}\n${scope}\n${sha256(canonical)}`).toString('hex');
  headers.authorization = `AWS4-HMAC-SHA256 Credential=${accessKeyId}/${scope}, SignedHeaders=${names.join(';')}, Signature=${signature}`;
  return headers;
}

const ENTITIES: Record<string, string> = { amp: '&', lt: '<', gt: '>', quot: '"', apos: "'" };
const unescapeXml = (text: string) =>
  text.replace(/&(?:#x([\da-f]+)|#(\d+)|(\w+));/gi, (all, hex?: string, dec?: string, name?: string) =>
    name ? (ENTITIES[name] ?? all) : String.fromCodePoint(hex ? parseInt(hex, 16) : Number(dec)),
  );
const escapeXml = (text: string) => text.replace(/[&<>"'\r\n]/g, (c) => `&#${c.charCodeAt(0)};`);
/** The text of the first `<name>` in a reply. The replies read here are flat, so an XML parser has nothing to add. */
const tag = (xml: string, name: string) => {
  const found = new RegExp(`<${name}>([^<]*)</${name}>`).exec(xml);
  return found ? unescapeXml(found[1]!) : '';
};

export async function readAll(body: AsyncIterable<Buffer>): Promise<Buffer> {
  const chunks: Buffer[] = [];
  for await (const chunk of body) chunks.push(chunk);
  return Buffer.concat(chunks);
}

/** One request and two more tries, as the AWS SDK does, for an answer or a broken connection that a retry can fix. */
const TRIES = 3;
const retryable = (status: number) => status === 429 || status >= 500;
const pause = (tried: number) => new Promise((done) => setTimeout(done, 50 * 2 ** tried));

export type S3Client = ReturnType<typeof createS3Client>;

export function createS3Client(options: S3Options) {
  const { bucket, pathStyle } = options;
  const origin = new URL(options.endpoint);
  const host = pathStyle ? origin.host : `${bucket}.${origin.host}`;
  const secure = origin.protocol === 'https:';
  const agent = new (secure ? https : http).Agent({ keepAlive: true, maxSockets: 50 });

  function send({ method, key = '', query = {}, headers = {}, body }: Call): Promise<http.IncomingMessage> {
    const path = `${pathStyle ? `/${encode(bucket)}` : ''}/${key.split('/').map(encode).join('/')}`;
    const search = Object.entries(query)
      .map(([name, value]) => `${encode(name)}=${encode(value)}`)
      .sort()
      .join('&');
    const signed = signV4({ method, path, query: search, headers: { ...headers, host }, body }, options);
    if (body !== undefined) signed['content-length'] = String(Buffer.byteLength(body));
    return new Promise((resolve, reject) => {
      (secure ? https : http)
        .request(`${origin.protocol}//${host}${path}${search && `?${search}`}`, { method, headers: signed, agent })
        .on('response', resolve)
        .on('error', reject)
        .end(body);
    });
  }

  /** The reply, with its body unread. Throws {@link S3Error} for a refusal. */
  async function call(request: Call): Promise<http.IncomingMessage> {
    for (let tried = 0; ; tried++) {
      const last = tried === TRIES - 1;
      let response: http.IncomingMessage;
      try {
        response = await send(request);
      } catch (error) {
        if (last) throw error;
        await pause(tried);
        continue;
      }
      const status = response.statusCode!;
      if (status < 300) return response;
      const xml = (await readAll(response)).toString();
      if (last || !retryable(status))
        throw new S3Error(tag(xml, 'Code') || (status === 404 ? 'NotFound' : `HTTP ${status}`), tag(xml, 'Message'), status);
      await pause(tried);
    }
  }

  const finish = async (request: Call) => (await readAll(await call(request))).toString();

  return {
    async put(key: string, body: Buffer | string, headers: Headers): Promise<void> {
      await finish({ method: 'PUT', key, body, headers });
    },
    /** `range` is an HTTP `Range` value. Read the body or destroy it: the connection waits for one of the two. */
    get: (key: string, range?: string) => call({ method: 'GET', key, headers: range ? { range } : {} }),
    async head(key: string): Promise<http.IncomingHttpHeaders> {
      const response = await call({ method: 'HEAD', key });
      response.resume();
      return response.headers;
    },
    async delete(key: string): Promise<void> {
      await finish({ method: 'DELETE', key });
    },
    /** Up to 1,000 keys. */
    async deleteMany(keys: string[]): Promise<void> {
      const objects = keys.map((key) => `<Object><Key>${escapeXml(key)}</Key></Object>`).join('');
      const body = `<Delete xmlns="http://s3.amazonaws.com/doc/2006-03-01/">${objects}<Quiet>true</Quiet></Delete>`;
      const headers = {
        'content-type': 'application/xml',
        'content-md5': createHash('md5').update(body).digest('base64'),
      };
      const reply = await finish({ method: 'POST', query: { delete: '' }, body, headers });
      // The store answers 200 and lists what it could not delete.
      if (reply.includes('<Error>')) throw new S3Error(tag(reply, 'Code'), tag(reply, 'Message'), 200);
    },
    /** What is stored under a prefix, page by page, at most `limit` objects. */
    async list(prefix: string, limit = Infinity): Promise<S3Object[]> {
      const objects: S3Object[] = [];
      let token = '';
      do {
        const query: Record<string, string> = { 'list-type': '2', prefix };
        query['max-keys'] = String(Math.min(1000, limit - objects.length));
        if (token) query['continuation-token'] = token;
        const reply = await finish({ method: 'GET', query });
        for (const [, entry] of reply.matchAll(/<Contents>(.*?)<\/Contents>/gs)) {
          const modified = tag(entry!, 'LastModified');
          objects.push({
            key: tag(entry!, 'Key'),
            size: Number(tag(entry!, 'Size')),
            etag: tag(entry!, 'ETag').replace(/"/g, ''),
            lastModified: modified ? new Date(modified) : null,
          });
        }
        token = tag(reply, 'IsTruncated') === 'true' ? tag(reply, 'NextContinuationToken') : '';
      } while (token && objects.length < limit);
      return objects;
    },
  };
}
