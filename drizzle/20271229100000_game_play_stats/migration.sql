CREATE TABLE "game_play_day" (
	"day" date,
	"version" varchar(12),
	"preset" varchar(20),
	"sessions" integer DEFAULT 0 NOT NULL,
	"minutes" bigint DEFAULT 0 NOT NULL,
	"fpsSum" bigint DEFAULT 0 NOT NULL,
	"slowSum" bigint DEFAULT 0 NOT NULL,
	"crewSum" bigint DEFAULT 0 NOT NULL,
	"planetSum" bigint DEFAULT 0 NOT NULL,
	CONSTRAINT "game_play_day_pkey" PRIMARY KEY("day","version","preset")
);

CREATE TABLE "game_play_step" (
	"day" date,
	"version" varchar(12),
	"step" varchar(40),
	"bucket" smallint,
	"finished" integer DEFAULT 0 NOT NULL,
	CONSTRAINT "game_play_step_pkey" PRIMARY KEY("day","version","step","bucket")
);
