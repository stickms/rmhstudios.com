CREATE TABLE "game_report_group" (
	"id" text PRIMARY KEY,
	"fingerprint" varchar(40) NOT NULL,
	"kind" varchar(5) NOT NULL,
	"message" varchar(300) NOT NULL,
	"topFrame" varchar(200) NOT NULL,
	"count" integer DEFAULT 1 NOT NULL,
	"firstSeenAt" timestamp(3) DEFAULT CURRENT_TIMESTAMP NOT NULL,
	"lastSeenAt" timestamp(3) DEFAULT CURRENT_TIMESTAMP NOT NULL,
	"firstVersion" varchar(12) NOT NULL,
	"lastVersion" varchar(12) NOT NULL,
	"versions" jsonb NOT NULL,
	"sample" jsonb NOT NULL,
	"resolvedAt" timestamp(3),
	"regressedAt" timestamp(3)
);

CREATE UNIQUE INDEX "game_report_group_fingerprint_key" ON "game_report_group" ("fingerprint");
CREATE INDEX "game_report_group_lastSeenAt_idx" ON "game_report_group" ("lastSeenAt");
