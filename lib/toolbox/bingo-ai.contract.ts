/**
 * Contract for the bingo card maker's AI helper. Client-safe: types only.
 *
 * Signed-in members only: the call is metered and budgeted like every AI call on the site. The page sends it only when
 * the member presses the button, and says what it sends.
 */
import { endpoint } from '@/lib/contract/endpoint';

/** Name a topic; get back squares for it and a title. 503 when AI is not configured. */
export const bingoAiApi = endpoint<{
  body: {
    topic: string;
    /** How many squares to write. */
    count: number;
    /** Squares already on the list, so none comes back twice. */
    existing?: string[] | undefined;
  };
  res: {
    title: string;
    items: string[];
  };
}>()({
  method: 'POST',
  path: '/api/toolbox/bingo-ai',
});
