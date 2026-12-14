/**
 * The User-Agent every outbound request of the research sources sends. It names the site, never a reader, an email
 * address or a key. Its own module so the request door (`http.server.ts`) and the OpenAlex client can both use it
 * without importing each other.
 */
export const USER_AGENT = 'rmhstudios-research/1.0 (+https://rmhstudios.com/rmh-research)';
