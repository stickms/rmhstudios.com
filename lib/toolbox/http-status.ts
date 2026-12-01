/**
 * HTTP status codes: the standard reason phrase (an English protocol term, as defined in the RFCs)
 * and a one-line plain meaning, for the Toolbox reference.
 */

export type StatusClass = '1xx' | '2xx' | '3xx' | '4xx' | '5xx';

export interface HttpStatus {
  code: number;
  name: string;
  meaning: string;
}

export const HTTP_STATUS: readonly HttpStatus[] = [
  { code: 100, name: 'Continue', meaning: 'The request headers arrived and look fine; the client should send the body.' },
  { code: 101, name: 'Switching Protocols', meaning: 'The server agrees to switch protocol, for example to WebSocket.' },
  { code: 102, name: 'Processing', meaning: 'The server has the request and is working on it; no response yet (WebDAV).' },
  { code: 103, name: 'Early Hints', meaning: 'Headers the client can use to start preloading while the real response is prepared.' },
  { code: 200, name: 'OK', meaning: 'The request succeeded and the response carries the result.' },
  { code: 201, name: 'Created', meaning: 'The request succeeded and a new resource was created.' },
  { code: 202, name: 'Accepted', meaning: 'The request was accepted for processing, which has not finished.' },
  { code: 203, name: 'Non-Authoritative Information', meaning: 'Success, but a proxy changed the response from the origin server.' },
  { code: 204, name: 'No Content', meaning: 'Success with nothing to send back.' },
  { code: 205, name: 'Reset Content', meaning: 'Success; the client should reset the form or view that sent the request.' },
  { code: 206, name: 'Partial Content', meaning: 'Only the byte range that was asked for is returned.' },
  { code: 207, name: 'Multi-Status', meaning: 'Several results in one response, one per resource (WebDAV).' },
  { code: 208, name: 'Already Reported', meaning: 'The members were already listed in an earlier part of the response (WebDAV).' },
  { code: 226, name: 'IM Used', meaning: 'The response is the result of applying instance manipulations to the resource.' },
  { code: 300, name: 'Multiple Choices', meaning: 'There is more than one possible response; the client should choose.' },
  { code: 301, name: 'Moved Permanently', meaning: 'The resource has a new permanent URL; update links and bookmarks.' },
  { code: 302, name: 'Found', meaning: 'The resource is temporarily at another URL; keep using the original.' },
  { code: 303, name: 'See Other', meaning: 'Fetch the result with a GET from another URL, typically after a POST.' },
  { code: 304, name: 'Not Modified', meaning: 'The cached copy is still good; no body is sent.' },
  { code: 307, name: 'Temporary Redirect', meaning: 'Repeat the same request, same method, at another URL for now.' },
  { code: 308, name: 'Permanent Redirect', meaning: 'Repeat the same request, same method, at the new permanent URL.' },
  { code: 400, name: 'Bad Request', meaning: 'The server cannot understand the request because it is malformed.' },
  { code: 401, name: 'Unauthorized', meaning: 'Authentication is required or failed; the client is not identified.' },
  { code: 402, name: 'Payment Required', meaning: 'Reserved for payment schemes; sometimes used for quota or billing limits.' },
  { code: 403, name: 'Forbidden', meaning: 'The server understood but refuses; the client is known and not allowed.' },
  { code: 404, name: 'Not Found', meaning: 'There is nothing at this URL, or the server will not say.' },
  { code: 405, name: 'Method Not Allowed', meaning: 'The URL exists but not for this HTTP method.' },
  { code: 406, name: 'Not Acceptable', meaning: 'The server cannot produce a response matching the Accept headers.' },
  { code: 407, name: 'Proxy Authentication Required', meaning: 'A proxy in the path needs credentials first.' },
  { code: 408, name: 'Request Timeout', meaning: 'The server gave up waiting for the request to arrive.' },
  { code: 409, name: 'Conflict', meaning: 'The request clashes with the current state of the resource.' },
  { code: 410, name: 'Gone', meaning: 'The resource used to exist and was removed on purpose.' },
  { code: 411, name: 'Length Required', meaning: 'The request needs a Content-Length header.' },
  { code: 412, name: 'Precondition Failed', meaning: 'A condition in the request headers did not hold on the server.' },
  { code: 413, name: 'Content Too Large', meaning: 'The request body is larger than the server accepts.' },
  { code: 414, name: 'URI Too Long', meaning: 'The URL is longer than the server will process.' },
  { code: 415, name: 'Unsupported Media Type', meaning: 'The request body format is not one the server supports.' },
  { code: 416, name: 'Range Not Satisfiable', meaning: 'The requested byte range lies outside the resource.' },
  { code: 417, name: 'Expectation Failed', meaning: 'The server cannot meet the Expect request header.' },
  { code: 418, name: "I'm a teapot", meaning: 'A joke from RFC 2324: the server is a teapot and will not brew coffee.' },
  { code: 421, name: 'Misdirected Request', meaning: 'The request went to a server that cannot answer for this host.' },
  { code: 422, name: 'Unprocessable Content', meaning: 'The request is well formed but its content fails validation.' },
  { code: 423, name: 'Locked', meaning: 'The resource is locked (WebDAV).' },
  { code: 424, name: 'Failed Dependency', meaning: 'The request failed because an earlier request it depended on failed (WebDAV).' },
  { code: 425, name: 'Too Early', meaning: 'The server will not risk processing a request that could be replayed.' },
  { code: 426, name: 'Upgrade Required', meaning: 'The client must switch to another protocol, named in the Upgrade header.' },
  { code: 428, name: 'Precondition Required', meaning: 'The server requires the request to be conditional, to avoid lost updates.' },
  { code: 429, name: 'Too Many Requests', meaning: 'The client is rate limited; wait for the Retry-After time.' },
  { code: 431, name: 'Request Header Fields Too Large', meaning: 'The headers, together or one of them, are too large.' },
  { code: 451, name: 'Unavailable For Legal Reasons', meaning: 'The content is blocked for legal reasons.' },
  { code: 500, name: 'Internal Server Error', meaning: 'The server hit an unexpected error it cannot describe.' },
  { code: 501, name: 'Not Implemented', meaning: 'The server does not support what the request needs.' },
  { code: 502, name: 'Bad Gateway', meaning: 'A gateway or proxy got an invalid response from the server behind it.' },
  { code: 503, name: 'Service Unavailable', meaning: 'The server is overloaded or down for maintenance; try again later.' },
  { code: 504, name: 'Gateway Timeout', meaning: 'A gateway or proxy timed out waiting for the server behind it.' },
  { code: 505, name: 'HTTP Version Not Supported', meaning: 'The server does not support this HTTP version.' },
  { code: 506, name: 'Variant Also Negotiates', meaning: 'A configuration error in content negotiation.' },
  { code: 507, name: 'Insufficient Storage', meaning: 'The server cannot store what the request needs (WebDAV).' },
  { code: 508, name: 'Loop Detected', meaning: 'The server found an infinite loop while processing (WebDAV).' },
  { code: 510, name: 'Not Extended', meaning: 'The request needs further extensions the server lacks.' },
  { code: 511, name: 'Network Authentication Required', meaning: 'The client must authenticate to reach the network, as at a captive portal.' },
];

export const statusClass = (code: number): StatusClass => `${Math.floor(code / 100)}xx` as StatusClass;

/** Match a code, class (`4xx`) or any words of the name or meaning. */
export function searchStatus(query: string): readonly HttpStatus[] {
  const q = query.trim().toLowerCase();
  if (!q) return HTTP_STATUS;
  const cls = /^([1-5])xx$/.exec(q);
  if (cls) return HTTP_STATUS.filter((s) => String(s.code).startsWith(cls[1] as string));
  const terms = q.split(/\s+/);
  return HTTP_STATUS.filter((s) => {
    const text = `${s.code} ${s.name} ${s.meaning}`.toLowerCase();
    return terms.every((t) => text.includes(t));
  });
}
