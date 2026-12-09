import { apiRoute } from '@/lib/api/route.server';
import { defineHandler } from '@/lib/api/handler.server';
import { prisma } from '@/lib/prisma.server';
import { z } from 'zod';
import { generatePersonaReply } from '@/lib/personas/chat.server';
import { personaVisibleTo } from '@/lib/personas/moderation.server';
import { assertAiBudget } from '@/lib/ai/budget.server';
import { withAiUser } from '@/lib/ai/metered-fetch.server';
import { aiQuotaExceeded, envCap } from '@/lib/ai/quota.server';

const schema = z.object({ message: z.string().min(1).max(1000) });

/** POST /api/personas/$id/chat — send a message and get the persona's reply. */
export const route = apiRoute('/api/personas/$id/chat', {
  POST: defineHandler(
    {
      rateLimit: {
        limit: 20,
        windowMs: 60_000,
        prefix: 'persona-chat',
        message: 'Slow down a moment',
      },
    },
    async ({ request, params, session }) => {
      const body = await request.json().catch(() => ({}));
      const parsed = schema.safeParse(body);
      if (!parsed.success) return Response.json({ error: 'Invalid message' }, { status: 400 });

      const persona = await prisma.aiPersona.findUnique({
        where: { id: params.id },
        select: { id: true, name: true, systemPrompt: true, isPublic: true, moderatedAt: true, ownerId: true },
      });
      if (!persona) return Response.json({ error: 'Not found' }, { status: 404 });
      if (!personaVisibleTo(persona, session.user.id)) {
        return Response.json({ error: 'Not found' }, { status: 404 });
      }

      // Every message is a paid model call: a per-account and a site-wide cap on the rate, the member's monthly
      // AI budget on the total, and the spend attributed to the member so the budget can see it.
      const userId = session.user.id;
      const limited = await aiQuotaExceeded(userId, {
        prefix: 'persona-chat',
        perUserPerMinute: 20,
        globalPerMinute: 300,
        globalPerDay: envCap('PERSONA_CHAT_DAILY_CAP', 20_000),
      });
      if (limited) {
        return Response.json(
          { error: 'Slow down a moment' },
          { status: 429, headers: { 'Retry-After': String(limited.retryAfter) } },
        );
      }
      await assertAiBudget(userId);

      const reply = await withAiUser(userId, () =>
        generatePersonaReply({
          personaId: persona.id,
          userId,
          systemPrompt: persona.systemPrompt,
          personaName: persona.name,
          userMessage: parsed.data.message.trim(),
        }),
      );

      return Response.json({ reply });
    },
  ),
});
