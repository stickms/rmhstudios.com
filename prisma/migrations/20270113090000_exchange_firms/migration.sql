-- AlterTable
ALTER TABLE "exchange_account" ADD COLUMN "firm_id" VARCHAR(32);

-- CreateTable
CREATE TABLE "exchange_firm_stats" (
    "id" BIGSERIAL NOT NULL,
    "firm_id" VARCHAR(32) NOT NULL,
    "ts" TIMESTAMPTZ(3) NOT NULL,
    "equity" BIGINT NOT NULL,
    "pnl_day" BIGINT NOT NULL,
    "pnl_season" BIGINT NOT NULL,
    "volume" BIGINT NOT NULL,
    "market_share" BIGINT NOT NULL,
    "avg_spread_bp" DOUBLE PRECISION NOT NULL,

    CONSTRAINT "exchange_firm_stats_pkey" PRIMARY KEY ("id")
);

-- CreateIndex
CREATE INDEX "exchange_firm_stats_firm_id_ts_idx" ON "exchange_firm_stats"("firm_id", "ts");
