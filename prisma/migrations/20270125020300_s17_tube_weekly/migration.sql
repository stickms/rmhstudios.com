-- s17-11: weekly watch parties. Columns only; the hourly job reads rooms by the existing (isPublic, scheduledFor) index.
ALTER TABLE "rmhtube_room" ADD COLUMN "repeatWeekly" BOOLEAN NOT NULL DEFAULT false;
ALTER TABLE "rmhtube_room" ADD COLUMN "repeatUntil" TIMESTAMP(3);
ALTER TABLE "rmhtube_room" ADD COLUMN "repeatTz" VARCHAR(64);
