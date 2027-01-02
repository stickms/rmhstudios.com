CREATE TABLE "page_speed_day" (
	"day" date,
	"route" varchar(120),
	"device" varchar(8),
	"metric" varchar(4),
	"bucket" smallint,
	"samples" integer DEFAULT 0 NOT NULL,
	CONSTRAINT "page_speed_day_pkey" PRIMARY KEY("day","route","device","metric","bucket")
);
