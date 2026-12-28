-- A business newsroom's own release, kept off the main site's blog surfaces; false for every existing Log.
ALTER TABLE "blog_post" ADD COLUMN "newsroomOnly" BOOLEAN NOT NULL DEFAULT false;
