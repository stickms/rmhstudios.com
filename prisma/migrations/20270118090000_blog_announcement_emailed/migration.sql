-- When a sitewide announcement was sent to the announcements mailing list; null until then.
ALTER TABLE "blog_post" ADD COLUMN "announcementEmailedAt" TIMESTAMP(3);
