-- RMexcHange trade-share cards (R10). Additive only: one new table and one boolean with a default on rmheet, so the
-- old image running during a blue/green swap never names either.

-- AlterTable
ALTER TABLE "rmheet" ADD COLUMN "hasTrade" BOOLEAN NOT NULL DEFAULT false;

-- CreateTable
CREATE TABLE "exchange_trade_share" (
    "id" TEXT NOT NULL,
    "post_id" TEXT NOT NULL,
    "user_id" TEXT NOT NULL,
    "season_id" BIGINT NOT NULL,
    "symbol" VARCHAR(8) NOT NULL,
    "status" VARCHAR(8) NOT NULL,
    "qty" BIGINT NOT NULL,
    "qty_decimals" INTEGER NOT NULL,
    "entry_px" BIGINT NOT NULL,
    "exit_px" BIGINT NOT NULL,
    "entry_at" TIMESTAMPTZ(3) NOT NULL,
    "exit_at" TIMESTAMPTZ(3) NOT NULL,
    "pnl" BIGINT NOT NULL,
    "pnl_bp" INTEGER NOT NULL,
    "show_amount" BOOLEAN NOT NULL,
    "chart_interval" VARCHAR(3) NOT NULL,
    "chart" JSONB NOT NULL,
    "created_at" TIMESTAMPTZ(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,

    CONSTRAINT "exchange_trade_share_pkey" PRIMARY KEY ("id")
);

-- CreateIndex
CREATE UNIQUE INDEX "exchange_trade_share_post_id_key" ON "exchange_trade_share"("post_id");

-- CreateIndex
CREATE INDEX "exchange_trade_share_user_id_created_at_idx" ON "exchange_trade_share"("user_id", "created_at");

-- AddForeignKey
ALTER TABLE "exchange_trade_share" ADD CONSTRAINT "exchange_trade_share_post_id_fkey" FOREIGN KEY ("post_id") REFERENCES "rmheet"("id") ON DELETE CASCADE ON UPDATE CASCADE;
