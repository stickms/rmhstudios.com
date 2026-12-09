export class RequestBodyTooLargeError extends Error {
  constructor(readonly maxBytes: number) {
    super(`Request body exceeds ${maxBytes} bytes`);
    this.name = 'RequestBodyTooLargeError';
  }
}

/**
 * Cancel a body (or its reader) that will not be read further, so its socket or tee branch is released. A cancel only
 * fails when the stream has already errored or closed, which leaves nothing to release, so the returned promise never
 * rejects. Await it to release before moving on; `void` it where awaiting could hang (one branch of a tee).
 */
export async function discardStream(
  stream: { cancel(reason?: unknown): Promise<void> } | null | undefined,
  reason?: unknown,
): Promise<void> {
  if (!stream) return;
  try {
    await stream.cancel(reason);
  } catch {
    // Already errored or closed: nothing left to release.
  }
}

/** Read a request stream while enforcing a real byte ceiling, including chunked bodies. */
export async function readRequestBodyLimited(request: Request, maxBytes: number): Promise<Uint8Array> {
  const declared = Number(request.headers.get('content-length') ?? 0);
  if (Number.isFinite(declared) && declared > maxBytes) throw new RequestBodyTooLargeError(maxBytes);
  if (!request.body) return new Uint8Array();

  const reader = request.body.getReader();
  const chunks: Uint8Array[] = [];
  let total = 0;
  try {
    while (true) {
      const { done, value } = await reader.read();
      if (done) break;
      total += value.byteLength;
      if (total > maxBytes) {
        // Not awaited: on one branch of a tee (a cloned request) the cancel settles only once the other branch is
        // cancelled too, so awaiting it would hang the refusal. The source is told at once either way.
        void discardStream(reader, 'request body too large');
        throw new RequestBodyTooLargeError(maxBytes);
      }
      chunks.push(value);
    }
  } finally {
    reader.releaseLock();
  }

  const combined = new Uint8Array(total);
  let offset = 0;
  for (const chunk of chunks) {
    combined.set(chunk, offset);
    offset += chunk.byteLength;
  }
  return combined;
}

/**
 * A copy of `request` whose body stops at `maxBytes`: reading past the cap (with `formData()`, `text()`, or a reader)
 * errors with {@link RequestBodyTooLargeError} instead of buffering the rest. Use it where a handler parses the body
 * itself, which `formData()` otherwise does in full, for a chunked body with no `Content-Length` as much as for one
 * that declares its size. A declared length over the cap throws at once. `onOverflow` runs when the cap is hit, for a
 * caller that must notice even if the reader swallowed the error.
 *
 * The copy carries the original's URL, method, headers and signal; it is a different object, so anything keyed on
 * the original request's identity does not see it.
 */
export function limitRequestBody(request: Request, maxBytes: number, onOverflow?: () => void): Request {
  const declared = Number(request.headers.get('content-length') ?? 0);
  if (Number.isFinite(declared) && declared > maxBytes) {
    onOverflow?.();
    throw new RequestBodyTooLargeError(maxBytes);
  }
  if (!request.body) return request;

  let total = 0;
  const limiter = new TransformStream<Uint8Array, Uint8Array>({
    transform(chunk, controller) {
      total += chunk.byteLength;
      if (total > maxBytes) {
        onOverflow?.();
        // Errors the readable side for the consumer and cancels the source, so the rest is never read.
        controller.error(new RequestBodyTooLargeError(maxBytes));
        return;
      }
      controller.enqueue(chunk);
    },
  });
  return new Request(request.url, {
    method: request.method,
    headers: request.headers,
    body: request.body.pipeThrough(limiter),
    signal: request.signal,
    duplex: 'half',
  } as RequestInit & { duplex: 'half' });
}

export async function readTextBodyLimited(request: Request, maxBytes: number): Promise<string> {
  return new TextDecoder().decode(await readRequestBodyLimited(request, maxBytes));
}

/**
 * Read a request's body through a clone, under the same ceiling, and leave the request itself readable. For a
 * wrapper that must bound a body its handler reads later (`request.json()` in a route file): the clone stops at the
 * ceiling, so the bytes the original keeps for its reader are bounded by it too. Throws `RequestBodyTooLargeError`
 * past the ceiling; `''` for a request with no body.
 */
export async function peekTextBodyLimited(request: Request, maxBytes: number): Promise<string> {
  const declared = Number(request.headers.get('content-length') ?? 0);
  if (Number.isFinite(declared) && declared > maxBytes) throw new RequestBodyTooLargeError(maxBytes);
  if (!request.body) return '';
  try {
    return await readTextBodyLimited(request.clone(), maxBytes);
  } catch (err) {
    // Over the cap the request is refused unread: cancel its branch as well, so the tee stops pulling the source.
    if (err instanceof RequestBodyTooLargeError) void discardStream(request.body);
    throw err;
  }
}
