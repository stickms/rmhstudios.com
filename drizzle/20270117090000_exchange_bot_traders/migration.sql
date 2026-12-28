-- RMexcHange trader bots (lib/exchange-bots): admin knobs on the bot worker's settings row, and one row per trading bot.
-- Additive only: new columns all have defaults or are nullable, and a new table, so the old image running during a
-- blue/green swap never names them.
-- AlterTable
ALTER TABLE "bot_worker_settings" ADD COLUMN "tradersEnabled" BOOLEAN NOT NULL DEFAULT false,
ADD COLUMN "traderSharePct" INTEGER NOT NULL DEFAULT 35,
ADD COLUMN "traderPersonas" INTEGER NOT NULL DEFAULT 5,
ADD COLUMN "traderPosters" INTEGER NOT NULL DEFAULT 3,
ADD COLUMN "traderTierSloppyPct" INTEGER NOT NULL DEFAULT 50,
ADD COLUMN "traderTierAveragePct" INTEGER NOT NULL DEFAULT 35,
ADD COLUMN "traderTierSkilledPct" INTEGER NOT NULL DEFAULT 15,
ADD COLUMN "traderBotOrdersPerMin" INTEGER NOT NULL DEFAULT 4,
ADD COLUMN "traderMaxOpenOrders" INTEGER NOT NULL DEFAULT 6,
ADD COLUMN "traderMaxPositionPct" INTEGER NOT NULL DEFAULT 25,
ADD COLUMN "traderGlobalOrdersPerMin" INTEGER NOT NULL DEFAULT 120,
ADD COLUMN "traderLlmCallsPerDay" INTEGER NOT NULL DEFAULT 0,
ADD COLUMN "traderLlmDay" VARCHAR(10),
ADD COLUMN "traderLlmCalls" INTEGER NOT NULL DEFAULT 0;

-- CreateTable
CREATE TABLE "exchange_bot_trader" (
    "botId" TEXT NOT NULL,
    "tier" VARCHAR(8) NOT NULL,
    "liquidity" BOOLEAN NOT NULL DEFAULT false,
    "poster" BOOLEAN NOT NULL DEFAULT false,
    "persona" BOOLEAN NOT NULL DEFAULT false,
    "strategy" JSONB,
    "strategyKind" VARCHAR(16),
    "strategyDay" VARCHAR(10),
    "strategyAt" TIMESTAMP(3),
    "state" JSONB NOT NULL DEFAULT '{}',
    "nextLookAt" TIMESTAMP(3),
    "ordersDay" VARCHAR(10),
    "ordersToday" INTEGER NOT NULL DEFAULT 0,
    "equity" VARCHAR(32),
    "lastPostAt" TIMESTAMP(3),
    "createdAt" TIMESTAMP(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,

    CONSTRAINT "exchange_bot_trader_pkey" PRIMARY KEY ("botId")
);

-- AddForeignKey
ALTER TABLE "exchange_bot_trader" ADD CONSTRAINT "exchange_bot_trader_botId_fkey" FOREIGN KEY ("botId") REFERENCES "user"("id") ON DELETE CASCADE ON UPDATE CASCADE;
