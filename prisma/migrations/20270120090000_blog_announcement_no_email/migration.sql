-- An announcement the admin chose not to email (lib/blog/announcement-email.server.ts skips it).
ALTER TABLE "blog_post" ADD COLUMN "announcementNoEmail" BOOLEAN NOT NULL DEFAULT false;
