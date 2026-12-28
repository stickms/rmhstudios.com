-- CreateTable
CREATE TABLE "exchange_archive" (
    "dataset" VARCHAR(16) NOT NULL,
    "day" DATE NOT NULL,
    "key" VARCHAR(128) NOT NULL,
    "bytes" BIGINT NOT NULL,
    "md5" VARCHAR(32) NOT NULL,
    "rows" BIGINT NOT NULL,
    "verified_at" TIMESTAMPTZ(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,

    CONSTRAINT "exchange_archive_pkey" PRIMARY KEY ("dataset","day")
);
