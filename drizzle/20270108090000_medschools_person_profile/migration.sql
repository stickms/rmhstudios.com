-- RMH Med Schools: server-only captured Admit profiles under the member pseudonym.
-- Additive: one new table and one nullable column; nothing changed or dropped.

-- AlterTable
ALTER TABLE "med_admit_member" ADD COLUMN "personProfileAt" TIMESTAMP(3);

-- CreateTable
CREATE TABLE "med_admit_person_profile" (
    "personHash" TEXT NOT NULL,
    "program" "MedProgram",
    "cycleYear" INTEGER NOT NULL,
    "gpa" DOUBLE PRECISION,
    "mcat" INTEGER,
    "profile" JSONB NOT NULL,
    "fetchedAt" TIMESTAMP(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,

    CONSTRAINT "med_admit_person_profile_pkey" PRIMARY KEY ("personHash")
);

-- CreateIndex
CREATE INDEX "med_admit_person_profile_cycleYear_idx" ON "med_admit_person_profile"("cycleYear");
