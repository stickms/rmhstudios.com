/**
 * Contract for the regex builder's AI helper. Client-safe: types only.
 *
 * Signed-in members only: the call is metered and budgeted like every AI call on the site. The
 * page sends it only when the member presses the button, and says what it sends.
 */
import { endpoint } from '@/lib/contract/endpoint';

/** Describe what to match; get back one pattern the page then tests. 503 when AI is not configured. */
export const regexAiApi = endpoint<{
  body: {
    prompt: string;
    pattern?: string | undefined;
    sample?: string | undefined;
  };
  res: {
    pattern: string;
    flags: string;
    explanation: string;
  };
}>()({
  method: 'POST',
  path: '/api/toolbox/regex-ai',
});
