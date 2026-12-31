CREATE TABLE "harbour" (
	"id" text PRIMARY KEY,
	"game" varchar(40) NOT NULL,
	"ownerId" text NOT NULL,
	"worldId" text,
	"name" varchar(60) NOT NULL,
	"code" varchar(8) NOT NULL,
	"about" jsonb DEFAULT '{}' NOT NULL,
	"seenAt" timestamp(3) DEFAULT CURRENT_TIMESTAMP NOT NULL,
	"createdAt" timestamp(3) DEFAULT CURRENT_TIMESTAMP NOT NULL
);

CREATE TABLE "harbour_route" (
	"aId" text,
	"bId" text,
	"createdAt" timestamp(3) DEFAULT CURRENT_TIMESTAMP NOT NULL,
	CONSTRAINT "harbour_route_pkey" PRIMARY KEY("aId","bId")
);

CREATE TABLE "harbour_voyage" (
	"id" text PRIMARY KEY,
	"fromId" text,
	"toId" text,
	"cargo" jsonb NOT NULL,
	"take" jsonb NOT NULL,
	"pay" jsonb NOT NULL,
	"state" varchar(8) DEFAULT 'open' NOT NULL,
	"turn" varchar(8) DEFAULT 'to' NOT NULL,
	"rev" integer DEFAULT 1 NOT NULL,
	"saidAt" timestamp(3) DEFAULT CURRENT_TIMESTAMP NOT NULL,
	"dueAt" timestamp(3) NOT NULL,
	"fromLanded" boolean DEFAULT false NOT NULL,
	"toLanded" boolean DEFAULT false NOT NULL,
	"createdAt" timestamp(3) DEFAULT CURRENT_TIMESTAMP NOT NULL
);

CREATE UNIQUE INDEX "harbour_code_key" ON "harbour" ("code");
CREATE INDEX "harbour_ownerId_game_idx" ON "harbour" ("ownerId","game");
CREATE INDEX "harbour_worldId_idx" ON "harbour" ("worldId");
CREATE INDEX "harbour_route_bId_idx" ON "harbour_route" ("bId");
CREATE INDEX "harbour_voyage_fromId_fromLanded_idx" ON "harbour_voyage" ("fromId","fromLanded");
CREATE INDEX "harbour_voyage_toId_toLanded_idx" ON "harbour_voyage" ("toId","toLanded");
ALTER TABLE "harbour" ADD CONSTRAINT "harbour_ownerId_fkey" FOREIGN KEY ("ownerId") REFERENCES "user"("id") ON DELETE CASCADE ON UPDATE CASCADE;
ALTER TABLE "harbour" ADD CONSTRAINT "harbour_worldId_fkey" FOREIGN KEY ("worldId") REFERENCES "hosted_world"("id") ON DELETE CASCADE ON UPDATE CASCADE;
ALTER TABLE "harbour_route" ADD CONSTRAINT "harbour_route_aId_fkey" FOREIGN KEY ("aId") REFERENCES "harbour"("id") ON DELETE CASCADE ON UPDATE CASCADE;
ALTER TABLE "harbour_route" ADD CONSTRAINT "harbour_route_bId_fkey" FOREIGN KEY ("bId") REFERENCES "harbour"("id") ON DELETE CASCADE ON UPDATE CASCADE;
ALTER TABLE "harbour_voyage" ADD CONSTRAINT "harbour_voyage_fromId_fkey" FOREIGN KEY ("fromId") REFERENCES "harbour"("id") ON DELETE SET NULL ON UPDATE CASCADE;
ALTER TABLE "harbour_voyage" ADD CONSTRAINT "harbour_voyage_toId_fkey" FOREIGN KEY ("toId") REFERENCES "harbour"("id") ON DELETE SET NULL ON UPDATE CASCADE;
