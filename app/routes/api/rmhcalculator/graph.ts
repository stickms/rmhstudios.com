/**
 * POST /api/rmhcalculator/graph — graph computation via DeepSeek.
 *
 * Auth → per-user rate limit (ai) → zod validate → stream. The response is
 * Server-Sent Events: `{type:'thinking',text}` reasoning deltas, then a terminal
 * `{type:'graph',data}` (the parsed series + view + ticks) and `{type:'done'}`,
 * or `{type:'error',message}`. Every plotted point is computed by the model —
 * see lib/rmhcalculator/calc.server.ts.
 */

import { createFileRoute } from '@tanstack/react-router';
import { defineHandler, refuseIfBanned } from '@/lib/api/handler.server';
import { auth } from '@/lib/auth';
import { withRateLimit } from '@/lib/rate-limit';
import { assertAiBudget } from '@/lib/ai/budget.server';
import { withAiUser } from '@/lib/ai/metered-fetch.server';
import { aiQuotaExceeded, envCap } from '@/lib/ai/quota.server';
import { graphRequestSchema } from '@/lib/rmhcalculator/types';
import {
  CalcEngineError,
  isCalculatorConfigured,
  streamGraph,
} from '@/lib/rmhcalculator/calc.server';

export const Route = createFileRoute('/api/rmhcalculator/graph')({
  server: {
    handlers: {
      POST: defineHandler(
        { auth: 'none', body: graphRequestSchema, allowEmptyBody: true },
        async ({ request, body }) => {
          if (!isCalculatorConfigured())
            return Response.json(
              { error: 'The calculator is unavailable right now.' },
              { status: 503 },
            );

          const session = await auth.api.getSession({ headers: request.headers });
          if (!session) return Response.json({ error: 'Unauthorized' }, { status: 401 });
          const suspended = refuseIfBanned(request, session.user);
          if (suspended) return suspended;

          // Graphing is heavier per call — a slightly tighter bucket than compute.
          const limited = withRateLimit(request, 'ai', {
            scope: session.user.id,
            prefix: 'rmhcalc-graph',
            limit: 12,
          });
          if (limited) return limited;

          // A paid model call: a per-account and a site-wide cap on the rate, the member's monthly AI budget on
          // the total, and the spend (the stream's included) attributed to the member so the budget can see it.
          const userId = session.user.id;
          const quota = await aiQuotaExceeded(userId, {
            prefix: 'rmhcalc-graph',
            perUserPerMinute: 12,
            globalPerMinute: 300,
            globalPerDay: envCap('RMHCALC_GRAPH_DAILY_CAP', 3_000),
          });
          if (quota) {
            return Response.json(
              { error: 'Too many requests' },
              { status: 429, headers: { 'Retry-After': String(quota.retryAfter) } },
            );
          }
          await assertAiBudget(userId);

          const encoder = new TextEncoder();
          const stream = withAiUser(userId, () => new ReadableStream({
            async start(controller) {
              const send = (data: unknown) =>
                controller.enqueue(encoder.encode(`data: ${JSON.stringify(data)}\n\n`));
              try {
                const gen = streamGraph(body);
                let step = await gen.next();
                while (!step.done) {
                  send({ type: 'thinking', text: step.value.text });
                  step = await gen.next();
                }
                send({ type: 'graph', data: step.value });
                send({ type: 'done' });
              } catch (err) {
                const message =
                  err instanceof CalcEngineError
                    ? err.message
                    : 'The graph failed. Please try again.';
                send({ type: 'error', message });
              } finally {
                controller.close();
              }
            },
          }));

          return new Response(stream, {
            headers: {
              'Content-Type': 'text/event-stream',
              'Cache-Control': 'no-cache, no-transform',
              Connection: 'keep-alive',
              'X-Accel-Buffering': 'no',
            },
          });
        },
      ),
    },
  },
});
