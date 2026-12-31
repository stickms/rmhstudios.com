CREATE TABLE "cloud_save" (
	"id" text PRIMARY KEY,
	"userId" text NOT NULL,
	"game" varchar(40) NOT NULL,
	"name" varchar(60) NOT NULL,
	"rev" integer DEFAULT 0 NOT NULL,
	"createdAt" timestamp(3) DEFAULT CURRENT_TIMESTAMP NOT NULL,
	"updatedAt" timestamp(3) NOT NULL
);

CREATE TABLE "cloud_save_version" (
	"id" text PRIMARY KEY,
	"saveId" text NOT NULL,
	"rev" integer NOT NULL,
	"storageKey" text NOT NULL,
	"sha256" varchar(64) NOT NULL,
	"size" integer NOT NULL,
	"version" varchar(32) NOT NULL,
	"format" integer NOT NULL,
	"playedSeconds" integer NOT NULL,
	"device" varchar(40),
	"createdAt" timestamp(3) DEFAULT CURRENT_TIMESTAMP NOT NULL
);

CREATE INDEX "cloud_save_userId_game_idx" ON "cloud_save" ("userId","game");
CREATE UNIQUE INDEX "cloud_save_version_saveId_rev_key" ON "cloud_save_version" ("saveId","rev");
ALTER TABLE "cloud_save" ADD CONSTRAINT "cloud_save_userId_fkey" FOREIGN KEY ("userId") REFERENCES "user"("id") ON DELETE CASCADE ON UPDATE CASCADE;
ALTER TABLE "cloud_save_version" ADD CONSTRAINT "cloud_save_version_saveId_fkey" FOREIGN KEY ("saveId") REFERENCES "cloud_save"("id") ON DELETE CASCADE ON UPDATE CASCADE;
