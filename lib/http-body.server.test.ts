import { describe, expect, it } from 'vitest';
import { limitRequestBody, readTextBodyLimited, RequestBodyTooLargeError } from './http-body.server';

describe('bounded request body reader', () => {
  it('reads a body below the ceiling', async () => {
    const request = new Request('https://example.com', {
      method: 'POST',
      body: 'hello',
    });
    await expect(readTextBodyLimited(request, 5)).resolves.toBe('hello');
  });

  it('rejects a chunked body after the streamed byte ceiling', async () => {
    const stream = new ReadableStream<Uint8Array>({
      start(controller) {
        controller.enqueue(new TextEncoder().encode('1234'));
        controller.enqueue(new TextEncoder().encode('5678'));
        controller.close();
      },
    });
    const request = new Request('https://example.com', {
      method: 'POST',
      body: stream,
      duplex: 'half',
    } as RequestInit & {
      duplex: 'half';
    });
    await expect(readTextBodyLimited(request, 6)).rejects.toBeInstanceOf(RequestBodyTooLargeError);
  });
});

/** A multipart body sent as a stream with no Content-Length, the way a chunked upload arrives. */
async function chunkedMultipart(fileBytes: number): Promise<Request> {
  const form = new FormData();
  form.append('image', new Blob([new Uint8Array(fileBytes)]), 'a.png');
  form.append('caption', 'hi');
  const encoded = new Request('https://example.com', { method: 'POST', body: form });
  const contentType = encoded.headers.get('content-type')!;
  const bytes = new Uint8Array(await encoded.arrayBuffer());
  const stream = new ReadableStream<Uint8Array>({
    start(controller) {
      for (let i = 0; i < bytes.length; i += 16 * 1024) controller.enqueue(bytes.subarray(i, i + 16 * 1024));
      controller.close();
    },
  });
  return new Request('https://example.com', {
    method: 'POST',
    headers: { 'content-type': contentType },
    body: stream,
    duplex: 'half',
  } as RequestInit & { duplex: 'half' });
}

describe('limitRequestBody', () => {
  it('stops formData() at the cap for a chunked multipart body, and reports the overflow', async () => {
    let overflowed = false;
    const capped = limitRequestBody(await chunkedMultipart(256 * 1024), 64 * 1024, () => {
      overflowed = true;
    });
    await expect(capped.formData()).rejects.toBeInstanceOf(RequestBodyTooLargeError);
    expect(overflowed).toBe(true);
  });

  it('parses a multipart body under the cap exactly as before', async () => {
    const capped = limitRequestBody(await chunkedMultipart(8 * 1024), 64 * 1024);
    const form = await capped.formData();
    expect(form.get('caption')).toBe('hi');
    expect((form.get('image') as File).size).toBe(8 * 1024);
  });

  it('refuses a declared Content-Length over the cap before reading anything', () => {
    const request = new Request('https://example.com', {
      method: 'POST',
      headers: { 'content-length': '999999' },
      body: 'x',
    });
    expect(() => limitRequestBody(request, 10)).toThrow(RequestBodyTooLargeError);
  });
});
