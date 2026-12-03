-- CreateTable
CREATE TABLE "exchange_season" (
    "id" BIGSERIAL NOT NULL,
    "seed" BIGINT NOT NULL,
    "starts_at" TIMESTAMPTZ(3) NOT NULL,
    "ends_at" TIMESTAMPTZ(3) NOT NULL,
    "status" VARCHAR(16) NOT NULL DEFAULT 'active',
    "created_at" TIMESTAMPTZ(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,

    CONSTRAINT "exchange_season_pkey" PRIMARY KEY ("id")
);

-- CreateTable
CREATE TABLE "exchange_account" (
    "id" BIGSERIAL NOT NULL,
    "user_id" TEXT,
    "is_bot" BOOLEAN NOT NULL DEFAULT false,
    "season_id" BIGINT NOT NULL,
    "cash" BIGINT NOT NULL,
    "reserved" BIGINT NOT NULL DEFAULT 0,
    "created_at" TIMESTAMPTZ(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,
    "updated_at" TIMESTAMPTZ(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,

    CONSTRAINT "exchange_account_pkey" PRIMARY KEY ("id")
);

-- CreateTable
CREATE TABLE "exchange_position" (
    "account_id" BIGINT NOT NULL,
    "symbol" VARCHAR(8) NOT NULL,
    "qty" BIGINT NOT NULL,
    "reserved" BIGINT NOT NULL DEFAULT 0,
    "avg_px" BIGINT NOT NULL DEFAULT 0,
    "updated_at" TIMESTAMPTZ(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,

    CONSTRAINT "exchange_position_pkey" PRIMARY KEY ("account_id","symbol")
);

-- CreateTable
CREATE TABLE "exchange_order" (
    "id" BIGINT NOT NULL,
    "account_id" BIGINT NOT NULL,
    "symbol" VARCHAR(8) NOT NULL,
    "side" VARCHAR(4) NOT NULL,
    "type" VARCHAR(8) NOT NULL,
    "price" BIGINT,
    "qty" BIGINT NOT NULL,
    "filled_qty" BIGINT NOT NULL DEFAULT 0,
    "tif" VARCHAR(4) NOT NULL,
    "post_only" BOOLEAN NOT NULL DEFAULT false,
    "client_order_id" VARCHAR(64),
    "status" VARCHAR(16) NOT NULL,
    "reject_reason" VARCHAR(32),
    "created_at" TIMESTAMPTZ(3) NOT NULL,
    "updated_at" TIMESTAMPTZ(3) NOT NULL,

    CONSTRAINT "exchange_order_pkey" PRIMARY KEY ("id")
);

-- CreateTable
CREATE TABLE "exchange_fill" (
    "id" BIGINT NOT NULL,
    "order_id" BIGINT NOT NULL,
    "account_id" BIGINT NOT NULL,
    "trade_id" BIGINT NOT NULL,
    "symbol" VARCHAR(8) NOT NULL,
    "side" VARCHAR(4) NOT NULL,
    "price" BIGINT NOT NULL,
    "qty" BIGINT NOT NULL,
    "fee" BIGINT NOT NULL,
    "liquidity" VARCHAR(5) NOT NULL,
    "ts" TIMESTAMPTZ(3) NOT NULL,

    CONSTRAINT "exchange_fill_pkey" PRIMARY KEY ("id")
);

-- CreateTable
CREATE TABLE "exchange_trade" (
    "id" BIGINT NOT NULL,
    "seq" BIGINT NOT NULL,
    "symbol" VARCHAR(8) NOT NULL,
    "price" BIGINT NOT NULL,
    "qty" BIGINT NOT NULL,
    "aggressor" VARCHAR(4) NOT NULL,
    "maker_order_id" BIGINT NOT NULL,
    "taker_order_id" BIGINT NOT NULL,
    "ts" TIMESTAMPTZ(3) NOT NULL,

    CONSTRAINT "exchange_trade_pkey" PRIMARY KEY ("id")
);

-- CreateTable
CREATE TABLE "exchange_candle" (
    "symbol" VARCHAR(8) NOT NULL,
    "interval" VARCHAR(3) NOT NULL,
    "t" TIMESTAMPTZ(3) NOT NULL,
    "o" BIGINT NOT NULL,
    "h" BIGINT NOT NULL,
    "l" BIGINT NOT NULL,
    "c" BIGINT NOT NULL,
    "v" BIGINT NOT NULL,

    CONSTRAINT "exchange_candle_pkey" PRIMARY KEY ("symbol","interval","t")
);

-- CreateTable
CREATE TABLE "exchange_news" (
    "id" BIGSERIAL NOT NULL,
    "ts" TIMESTAMPTZ(3) NOT NULL,
    "symbols" TEXT[],
    "headline" VARCHAR(280) NOT NULL,

    CONSTRAINT "exchange_news_pkey" PRIMARY KEY ("id")
);

-- CreateTable
CREATE TABLE "exchange_journal" (
    "seq" BIGINT NOT NULL,
    "ts" TIMESTAMPTZ(3) NOT NULL,
    "event" JSONB NOT NULL,

    CONSTRAINT "exchange_journal_pkey" PRIMARY KEY ("seq")
);

-- CreateTable
CREATE TABLE "exchange_snapshot" (
    "id" BIGSERIAL NOT NULL,
    "seq" BIGINT NOT NULL,
    "state" BYTEA NOT NULL,
    "created_at" TIMESTAMPTZ(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,

    CONSTRAINT "exchange_snapshot_pkey" PRIMARY KEY ("id")
);

-- CreateTable
CREATE TABLE "exchange_volume_daily" (
    "user_id" TEXT NOT NULL,
    "day" DATE NOT NULL,
    "notional" BIGINT NOT NULL,

    CONSTRAINT "exchange_volume_daily_pkey" PRIMARY KEY ("user_id","day")
);

-- CreateIndex
CREATE INDEX "exchange_season_status_idx" ON "exchange_season"("status");

-- CreateIndex
CREATE INDEX "exchange_account_user_id_idx" ON "exchange_account"("user_id");

-- CreateIndex
CREATE UNIQUE INDEX "exchange_account_season_id_user_id_key" ON "exchange_account"("season_id", "user_id");

-- CreateIndex
CREATE INDEX "exchange_order_account_id_status_idx" ON "exchange_order"("account_id", "status");

-- CreateIndex
CREATE INDEX "exchange_order_account_id_created_at_idx" ON "exchange_order"("account_id", "created_at");

-- CreateIndex
CREATE INDEX "exchange_fill_account_id_ts_idx" ON "exchange_fill"("account_id", "ts");

-- CreateIndex
CREATE INDEX "exchange_fill_account_id_symbol_ts_idx" ON "exchange_fill"("account_id", "symbol", "ts");

-- CreateIndex
CREATE INDEX "exchange_trade_symbol_id_idx" ON "exchange_trade"("symbol", "id");

-- CreateIndex
CREATE INDEX "exchange_trade_ts_idx" ON "exchange_trade"("ts");

-- CreateIndex
CREATE INDEX "exchange_news_ts_idx" ON "exchange_news"("ts");

-- CreateIndex
CREATE INDEX "exchange_journal_ts_idx" ON "exchange_journal"("ts");

-- CreateIndex
CREATE INDEX "exchange_snapshot_seq_idx" ON "exchange_snapshot"("seq");

-- AddForeignKey
ALTER TABLE "exchange_account" ADD CONSTRAINT "exchange_account_season_id_fkey" FOREIGN KEY ("season_id") REFERENCES "exchange_season"("id") ON DELETE CASCADE ON UPDATE CASCADE;

-- AddForeignKey
ALTER TABLE "exchange_position" ADD CONSTRAINT "exchange_position_account_id_fkey" FOREIGN KEY ("account_id") REFERENCES "exchange_account"("id") ON DELETE CASCADE ON UPDATE CASCADE;

