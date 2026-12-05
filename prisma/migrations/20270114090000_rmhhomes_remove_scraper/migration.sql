-- rmh:contract-ok The RMHHomes RSS scraper is removed: its tables and the external-listing columns on home_listing are unused, and the code that read them (homes-worker, /admin/homes, the "source" filter, the aggregated-listing UI) ships in this release.
-- migration-safety: acknowledged[drop-column] source, sourceRefId, externalId, externalUrl, sourceName and lastSeenAt only held scraped listings; no RSS source was configured and nothing reads them after this release
-- migration-safety: acknowledged[drop-table] home_source and home_scrape_run only served the removed scraper
-- migration-safety: acknowledged[drop-type] HomeListingSource, HomeSourceProvider, HomeSourceStatus and HomeRunTrigger are only used by the dropped columns and tables

-- Scraped listings have no author and no reason to exist once the scraper is gone (favorites and price changes cascade).
DELETE FROM "home_listing" WHERE "source" = 'EXTERNAL';

-- DropForeignKey
ALTER TABLE "home_listing" DROP CONSTRAINT "home_listing_sourceRefId_fkey";

-- DropIndex
DROP INDEX "home_listing_sourceRefId_externalId_key";

-- DropIndex
DROP INDEX "home_listing_source_status_createdAt_idx";

-- AlterTable
ALTER TABLE "home_listing" DROP COLUMN "source",
DROP COLUMN "sourceRefId",
DROP COLUMN "externalId",
DROP COLUMN "externalUrl",
DROP COLUMN "sourceName",
DROP COLUMN "lastSeenAt";

-- DropTable
DROP TABLE "home_source";

-- DropTable
DROP TABLE "home_scrape_run";

-- DropEnum
DROP TYPE "HomeListingSource";

-- DropEnum
DROP TYPE "HomeSourceProvider";

-- DropEnum
DROP TYPE "HomeSourceStatus";

-- DropEnum
DROP TYPE "HomeRunTrigger";
