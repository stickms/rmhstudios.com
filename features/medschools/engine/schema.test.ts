import { readdirSync, readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { columnNamesOf, columnOf, enumOf, indexesOf, modelsOf, relationsOf, tableOf } from '@/lib/db/schema-facts';
import * as medschoolsTables from '@/lib/db/schema/medschools';

const PERSON_LIKE = /user.*name|author|avatar|display/i;

interface Scanned {
  model: string;
  fields: string[];
}

/** Every model of the med schools schema file, with its columns in order. */
const medModels = (): Scanned[] =>
  modelsOf()
    .filter((model) => model in medschoolsTables)
    .map((model) => ({ model, fields: columnNamesOf(model) }));

/** One model's columns, or undefined when the med schools file has no such model. */
const fieldsOf = (model: string) => medModels().find((m) => m.model === model)?.fields;

/** The columns of each unique index (the primary key is the first entry of `indexesOf`, and is left out). */
const uniques = (model: string) =>
  indexesOf(model)
    .slice(1)
    .filter((i) => i.unique && i.where === undefined)
    .map((i) => i.columns);

/**
 * The only models that may carry their owner's `userId`. A name list, not a prefix: `medTrackerApplication`,
 * `medTrackerMilestone` and `medSchoolListItem` reach their owner only through a parent.
 */
const USER_OWNED = new Set([
  'medTrackerCycle',
  'medSchoolList',
  'medUserPrefs',
  'medSchoolFollow',
  'medQaLimitRequest',
  'medApplicantProfile',
]);

/** `model.field` for every column that could hold a person identifier. */
function forbiddenColumns(models: readonly Scanned[]): string[] {
  const hits: string[] = [];
  for (const { model, fields } of models) {
    const allowsUserId = USER_OWNED.has(model);
    for (const f of fields) {
      if (PERSON_LIKE.test(f) || (f === 'userId' && !allowsUserId)) hits.push(`${model}.${f}`);
    }
  }
  return hits;
}

describe('medschools anonymization schema', () => {
  it('the med schools tables have no person-like columns', () => {
    expect(medModels().length).toBeGreaterThanOrEqual(36);
    expect(forbiddenColumns(medModels())).toEqual([]);
  });

  it('the checker catches the columns it exists to catch', () => {
    const bad: Scanned[] = [
      { model: 'medCycleEvent', fields: ['id', 'authorName', 'username', 'avatarUrl', 'displayName', 'userId'] },
      { model: 'medTrackerCycle', fields: ['id', 'userId'] },
      { model: 'medSchoolList', fields: ['id', 'userId'] },
      { model: 'medUserPrefs', fields: ['userId'] },
      { model: 'medSchoolListItem', fields: ['id', 'userId'] },
      { model: 'medTrackerMilestone', fields: ['id', 'userId'] },
      { model: 'medTrackerApplication', fields: ['id', 'userId'] },
    ];
    const hits = forbiddenColumns(bad);
    expect(hits).toEqual([
      'medCycleEvent.authorName',
      'medCycleEvent.username',
      'medCycleEvent.avatarUrl',
      'medCycleEvent.displayName',
      'medCycleEvent.userId',
      'medSchoolListItem.userId',
      'medTrackerMilestone.userId',
      'medTrackerApplication.userId',
    ]);
    expect(hits).not.toContain('medTrackerCycle.userId');
    expect(hits).not.toContain('medSchoolList.userId');
    expect(hits).not.toContain('medUserPrefs.userId');
  });

  it("MedCycleEvent has exactly the spec's columns", () => {
    const fields = fieldsOf('medCycleEvent');
    expect(fields).toEqual([
      'id',
      'schoolId',
      'cycleYear',
      'program',
      'eventType',
      'occurredAt',
      'source',
      'dedupeHash',
      'inState',
      'ingestedAt',
    ]);
  });

  it('MedCycleCount unique key is (school, program, cycle, date, type, source)', () => {
    expect(uniques('medCycleCount')).toEqual([['schoolId', 'program', 'cycleYear', 'date', 'eventType', 'source']]);
  });

  it("MedAdmitCycleTotal holds Admit's published counts for a school and cycle, nothing person-shaped", () => {
    const fields = fieldsOf('medAdmitCycleTotal');
    expect(fields, 'model missing').toBeDefined();
    expect([...fields!].sort()).toEqual(
      [
        'acceptances',
        'applications',
        'cycleYear',
        'fetchedAt',
        'id',
        'interviews',
        'rejections',
        'schoolId',
        'updatedAt',
      ].sort(),
    );
    expect(forbiddenColumns(medModels()).filter((c) => c.startsWith('medAdmitCycleTotal.'))).toEqual([]);
    expect(uniques('medAdmitCycleTotal')).toEqual([['schoolId', 'cycleYear']]);
    expect(tableOf('medAdmitCycleTotal')).toBe('med_admit_cycle_total');
  });

  it('MedAdmitMember holds only a hashed member id and progress, and passes the person-like check', () => {
    const fields = fieldsOf('medAdmitMember');
    expect(fields).toEqual([
      'memberHash',
      'state',
      'attempts',
      'personAt',
      'personProfileAt',
      'createdAt',
      'updatedAt',
    ]);
    // a hash column is fine; a raw id or a person column is not
    expect(forbiddenColumns(medModels()).filter((c) => c.startsWith('medAdmitMember.'))).toEqual([]);
    expect(forbiddenColumns([{ model: 'medAdmitMember', fields: ['memberUserId', 'authorHash'] }])).toEqual([
      'medAdmitMember.authorHash',
    ]);
  });

  it('MedAdmitPersonEvent is the server-only pseudonymous interview table: pinned columns, no id, no other key', () => {
    const fields = fieldsOf('medAdmitPersonEvent');
    expect(fields).toEqual([
      'id',
      'personHash',
      'schoolId',
      'cycleYear',
      'program',
      'eventType',
      'occurredAt',
      'createdAt',
    ]);
    expect(forbiddenColumns(medModels()).filter((c) => c.startsWith('medAdmitPersonEvent.'))).toEqual([]);
    expect(uniques('medAdmitPersonEvent')).toContainEqual(['personHash', 'schoolId', 'cycleYear', 'eventType']);
  });

  it('MedAdmitPersonProfile is server-only: pinned columns, a hash key, no relation, no id column', () => {
    const fields = fieldsOf('medAdmitPersonProfile');
    expect(fields).toEqual(['personHash', 'program', 'cycleYear', 'gpa', 'mcat', 'profile', 'fetchedAt']);
    expect(forbiddenColumns(medModels()).filter((c) => c.startsWith('medAdmitPersonProfile.'))).toEqual([]);
    expect(indexesOf('medAdmitPersonProfile')[0]!.columns).toEqual(['personHash']);
    expect(relationsOf('medAdmitPersonProfile')).toEqual([]);
  });

  it('MedAdmitForumThread holds counts and a hashed cursor only: no post text, id or person column', () => {
    const fields = fieldsOf('medAdmitForumThread');
    expect(fields).toEqual([
      'id',
      'schoolId',
      'cycleYear',
      'remoteCount',
      'cursorOffset',
      'cursorPostHash',
      'postsProcessed',
      'lastPostAt',
      'parkedAt',
      'failCount',
      'createdAt',
      'updatedAt',
    ]);
    expect(forbiddenColumns(medModels()).filter((c) => c.startsWith('medAdmitForumThread.'))).toEqual([]);
    expect(uniques('medAdmitForumThread')).toContainEqual(['schoolId', 'cycleYear']);
  });

  it('new Admit columns pass the person-like check', () => {
    expect(fieldsOf('medInterviewQuestion')).toBeDefined();
    expect(fieldsOf('medInterviewProfile')).toBeDefined();
    expect(forbiddenColumns(medModels())).toEqual([]);
  });

  it('MedSchoolStats unique includes source and residence', () => {
    expect(uniques('medSchoolStats')).toEqual([['schoolId', 'program', 'cycleYear', 'source', 'residence']]);
    expect(columnOf('medSchoolStats', 'program')).toMatchObject({ type: 'MedProgram', nullable: true });
  });

  it('MedEventType has WITHDRAWN and HOLD', () => {
    expect(enumOf('MedEventType')).toEqual(expect.arrayContaining(['WITHDRAWN', 'HOLD']));
  });

  it('MedInterviewQuestion.dedupeHash is unique', () => {
    expect(uniques('medInterviewQuestion')).toContainEqual(['dedupeHash']);
    expect(columnOf('medInterviewQuestion', 'dedupeHash')).toMatchObject({ type: 'text', nullable: false });
  });

  it('MedSdnThread exists with no person-like column', () => {
    const fields = fieldsOf('medSdnThread');
    expect(fields).toEqual([
      'threadId',
      'slug',
      'schoolId',
      'cycleYear',
      'degree',
      'archive',
      'repliesSeen',
      'repliesDone',
      'lastActivityAt',
      'cursorPage',
      'cursorPostHash',
      'postsProcessed',
      'parkedAt',
      'failCount',
      'createdAt',
      'updatedAt',
    ]);
    expect(forbiddenColumns(medModels())).toEqual([]);
  });

  it('MedSdnThread has cursorPostHash and no postId column', () => {
    const fields = fieldsOf('medSdnThread');
    expect(fields).toContain('cursorPostHash');
    expect(fields!.some((f) => /^post(Id)?$|postId/i.test(f))).toBe(false);
  });

  it('MedInterviewProfile has the SDN columns', () => {
    const fields = fieldsOf('medInterviewProfile');
    expect(fields).toEqual([
      'id',
      'schoolId',
      'source',
      'format',
      'fileType',
      'avgDifficulty',
      'interviewCount',
      'feedbackPositive',
      'feedbackNegative',
      'feedbackBefore',
      'fetchedAt',
      'interviewStyle',
      'interviewLength',
      'avgStress',
      'avgImpression',
      'inStateCount',
      'outOfStateCount',
    ]);
  });

  it('no MedInterviewDate model exists', () => {
    expect(modelsOf()).not.toContain('medInterviewDate');
  });

  describe('phase 4: private tracker, lists and preferences', () => {
    it('only the three owner models (and the phase 7 follow, the phase 6 limit request and the phase D stats) carry userId', () => {
      for (const m of medModels()) {
        const has = m.fields.includes('userId');
        expect(has, m.model).toBe(USER_OWNED.has(m.model) && m.model !== 'medSchoolFollow');
      }
      for (const name of ['medTrackerApplication', 'medTrackerMilestone', 'medSchoolListItem']) {
        expect(fieldsOf(name), name).not.toContain('userId');
      }
    });

    it('pins the uniques the contributors = count maths rests on (D4)', () => {
      expect(uniques('medTrackerCycle')).toContainEqual(['userId', 'cycleYear']);
      expect(uniques('medTrackerApplication')).toContainEqual(['cycleId', 'schoolId', 'program']);
      expect(uniques('medTrackerMilestone')).toContainEqual(['applicationId', 'type']);
    });

    it('a tracker application always has a program', () => {
      expect(columnOf('medTrackerApplication', 'program')).toMatchObject({ type: 'MedProgram', nullable: false });
    });

    it('sharing defaults off', () => {
      expect(columnOf('medTrackerCycle', 'shareAnonymously')).toMatchObject({
        type: 'boolean',
        nullable: false,
        default: false,
      });
    });

    it('a list item program is a non-null ANY | REG | PHD enum with a plain unique (Q10)', () => {
      expect(enumOf('MedListProgram')).toEqual(['ANY', 'REG', 'PHD']);
      expect(columnOf('medSchoolListItem', 'program')).toMatchObject({ type: 'MedListProgram', nullable: false });
      expect(uniques('medSchoolListItem')).toContainEqual(['listId', 'schoolId', 'program']);
    });

    it('MedProgramFilter is ALL | REG | PHD and MedMilestoneType has the eleven types', () => {
      expect(enumOf('MedProgramFilter')).toEqual(['ALL', 'REG', 'PHD']);
      expect(enumOf('MedMilestoneType')).toEqual([
        'SUBMITTED',
        'COMPLETE',
        'SECONDARY',
        'SECONDARY_SUBMITTED',
        'INTERVIEW',
        'WAITLIST',
        'REJECTION',
        'ACCEPTANCE',
        'MATRICULATED',
        'WITHDRAWN',
        'HOLD',
      ]);
    });

    it('MedCycleEvent gains no column for the tracker (no link back to a milestone)', () => {
      expect(fieldsOf('medCycleEvent')!.some((f) => /milestone|tracker|user/i.test(f))).toBe(false);
      expect(fieldsOf('medTrackerMilestone')!.some((f) => /hash|event/i.test(f))).toBe(false);
    });

    it('the migration is additive and has no partial index (Q10)', () => {
      const dir = readdirSync('drizzle').find((d) => d.endsWith('_medschools_tracker'));
      expect(dir).toBeDefined();
      const sql = readFileSync(`drizzle/${dir}/migration.sql`, 'utf8');
      expect(sql).toContain('CREATE TABLE "med_tracker_cycle"');
      expect(sql).toContain('CREATE TABLE "med_school_list_item"');
      expect(sql).not.toMatch(/WHERE\s+"program"/i);
      expect(sql).not.toMatch(/\bDROP\b/i);
    });
  });
  describe('phase 5: forecasts and wait curves (aggregate only)', () => {
    const migration = () => {
      const dir = readdirSync('drizzle').find((d) => d.endsWith('_medschools_forecast'));
      expect(dir).toBeDefined();
      return readFileSync(`drizzle/${dir}/migration.sql`, 'utf8');
    };

    it('both models exist and carry no person column or userId', () => {
      for (const name of ['medForecast', 'medWaitCurve']) {
        const fields = fieldsOf(name);
        expect(fields, name).toBeDefined();
        expect(
          fields!.some(
            (f) => PERSON_LIKE.test(f) || f === 'userId' || /^member$|memberId|applicationId|cycleId/i.test(f),
          ),
        ).toBe(false);
        expect(USER_OWNED.has(name)).toBe(false);
      }
    });

    it('pins the uniques the job upserts on', () => {
      expect(uniques('medForecast')).toContainEqual(['schoolId', 'program', 'cycleYear', 'eventType', 'source']);
      expect(uniques('medWaitCurve')).toContainEqual(['schoolId', 'program']);
    });

    it('MedWaitCurve has exactly the aggregate columns', () => {
      expect(fieldsOf('medWaitCurve')).toEqual([
        'id',
        'schoolId',
        'program',
        'asOf',
        'computedAt',
        'members',
        'invited',
        'maxDay',
        'curve',
      ]);
    });

    it('the migration creates both tables and the enum and drops nothing', () => {
      const sql = migration();
      expect(sql).toContain('CREATE TABLE "med_forecast"');
      expect(sql).toContain('CREATE TABLE "med_wait_curve"');
      expect(sql).toContain('CREATE TYPE "MedForecastMode"');
      expect(sql).not.toMatch(/\bDROP\b/i);
    });

    it('the per-source migration makes source required and re-keys the unique', () => {
      const dir = readdirSync('drizzle').find((d) => d.endsWith('_medschools_forecast_per_source'));
      expect(dir).toBeDefined();
      const sql = readFileSync(`drizzle/${dir}/migration.sql`, 'utf8');
      expect(sql).toContain('ALTER COLUMN "source" SET NOT NULL');
      expect(sql).toContain('DROP INDEX "med_forecast_schoolId_program_cycleYear_eventType_key"');
      expect(sql).toContain('CREATE UNIQUE INDEX "med_forecast_schoolId_program_cycleYear_eventType_source_key"');
    });
  });

  describe('phase 6: Q&A keeps nothing', () => {
    it('has no MedAsk or MedQa model, except the limit request (R19: a reason and a reply, no question)', () => {
      const names = medModels()
        .filter((m) => /^med(Ask|Qa|Qna|Chat|Conversation)/i.test(m.model))
        .map((m) => m.model);
      expect(names).toEqual(['medQaLimitRequest']);
      expect(fieldsOf('medQaLimitRequest')?.sort()).toEqual([
        'adminNote',
        'createdAt',
        'decidedAt',
        'decidedBy',
        'id',
        'note',
        'revokeNote',
        'revokedAt',
        'revokedBy',
        'status',
        'userId',
      ]);
    });

    it('no Med model has a column that could hold a question or an answer (the scraped, anonymised interview questions and the secondary prompts excepted)', () => {
      const hits: string[] = [];
      for (const { model, fields } of medModels()) {
        // The anonymised interview questions and the secondary-application prompts (institutional text, no person) are
        // the two places a "question" or "prompt" column is the point; the secondaries tests pin their exact columns.
        if (model === 'medInterviewQuestion' || /^medSecondary/.test(model)) continue;
        for (const f of fields) if (/question|answer|prompt|query|chat|transcript/i.test(f)) hits.push(`${model}.${f}`);
      }
      expect(hits).toEqual([]);
    });
  });
  describe('secondaries: institutional prompts, no person and no drafts', () => {
    const migration = () => {
      const dir = readdirSync('drizzle').find((d) => d.endsWith('_medschools_secondaries'));
      expect(dir).toBeDefined();
      return readFileSync(`drizzle/${dir}/migration.sql`, 'utf8');
    };
    const NAMES = ['medSecondaryPrompt', 'medSecondaryObservation', 'medSecondaryCheck'];

    it('the three models exist, carry no person column or userId, and are not user-owned', () => {
      for (const name of NAMES) {
        const fields = fieldsOf(name);
        expect(fields, name).toBeDefined();
        expect(
          fields!.some((f) => PERSON_LIKE.test(f) || f === 'userId' || /handle|post|author|draft|note/i.test(f)),
        ).toBe(false);
        expect(USER_OWNED.has(name)).toBe(false);
      }
    });

    it('pins the uniques the store upserts on', () => {
      expect(uniques('medSecondaryPrompt')).toContainEqual(['schoolId', 'program', 'key']);
      expect(uniques('medSecondaryObservation')).toContainEqual(['promptId', 'cycleYear', 'source']);
      expect(uniques('medSecondaryCheck')).toContainEqual(['schoolId', 'source']);
    });

    it('pins every column (nothing person-shaped, and no draft or note, can be added silently)', () => {
      expect(fieldsOf('medSecondaryPrompt')).toEqual([
        'id',
        'schoolId',
        'program',
        'key',
        'text',
        'themes',
        'themesVersion',
        'createdAt',
        'updatedAt',
      ]);
      expect(fieldsOf('medSecondaryObservation')).toEqual([
        'id',
        'promptId',
        'cycleYear',
        'source',
        'limitKind',
        'limitValue',
        'optional',
        'sourceRef',
        'firstSeenAt',
        'lastCheckedAt',
      ]);
      expect(fieldsOf('medSecondaryCheck')).toEqual(['id', 'schoolId', 'source', 'checkedAt', 'status', 'promptCount']);
    });

    it('the admissions-policy and turnaround tables are institutional text and counts: no person column, pinned', () => {
      for (const name of ['medSchoolAdmissionsPolicy', 'medSecondaryTurnaround']) {
        const fields = fieldsOf(name);
        expect(fields, name).toBeDefined();
        expect(
          fields!.some((f) => PERSON_LIKE.test(f) || f === 'userId' || /handle|post|author|member\b/i.test(f)),
        ).toBe(false);
        expect(USER_OWNED.has(name)).toBe(false);
      }
      expect(fieldsOf('medSchoolAdmissionsPolicy')).toEqual([
        'id',
        'schoolId',
        'program',
        'rolling',
        'evidence',
        'url',
        'checkedOn',
        'source',
      ]);
      expect(fieldsOf('medSecondaryTurnaround')).toEqual([
        'id',
        'schoolId',
        'program',
        'asOf',
        'computedAt',
        'members',
        'p25Days',
        'medianDays',
        'p75Days',
      ]);
      expect(uniques('medSchoolAdmissionsPolicy')).toContainEqual(['schoolId', 'program']);
      expect(uniques('medSecondaryTurnaround')).toContainEqual(['schoolId', 'program']);
    });

    it('themes is a plain string array', () => {
      expect(columnOf('medSecondaryPrompt', 'themes')?.type).toBe('text[]');
    });

    it('the enums are exact: three sources (ADMIT, SDN, SCHOOL), not a value on MedSource', () => {
      expect(enumOf('MedPromptSource')).toEqual(['ADMIT', 'SDN', 'SCHOOL']);
      expect(enumOf('MedLimitKind')).toEqual(['WORDS', 'CHARS']);
      expect(enumOf('MedCheckStatus')).toEqual(['OK', 'EMPTY', 'UNAVAILABLE']);
      expect(enumOf('MedSource')).not.toContain('SCHOOL');
    });

    it('the migration creates the three tables and enums, adds the private milestone, and drops nothing', () => {
      const sql = migration();
      for (const t of ['med_secondary_prompt', 'med_secondary_observation', 'med_secondary_check']) {
        expect(sql).toContain(`CREATE TABLE "${t}"`);
      }
      for (const e of ['MedPromptSource', 'MedLimitKind', 'MedCheckStatus'])
        expect(sql).toContain(`CREATE TYPE "${e}"`);
      expect(sql).toContain(`ALTER TYPE "MedMilestoneType" ADD VALUE 'SECONDARY_SUBMITTED'`);
      expect(sql).not.toMatch(/\bDROP\b/i);
    });

    it('the migration sorts after every other medschools migration', () => {
      const dirs = readdirSync('drizzle').filter((d) => /^\d{14}_/.test(d));
      const mine = dirs.find((d) => d.endsWith('_medschools_secondaries')) ?? '';
      // The school-pages and turnaround tables are this feature's own follow-up and sort after it, on purpose.
      const others = dirs.filter(
        (d) =>
          d.includes('medschools') &&
          d !== mine &&
          !d.endsWith('_medschools_school_pages_turnaround') &&
          !d.endsWith('_medschools_matriculated') &&
          !d.endsWith('_medschools_school_facts') &&
          !d.endsWith('_medschools_admit_curriculum') &&
          !d.endsWith('_medschools_mdphd_sources') &&
          !d.endsWith('_medschools_applicant_stats') &&
          !d.endsWith('_medschools_retire_drew_ucla') &&
          !d.endsWith('_medschools_forecast_per_source') &&
          // Admit's published per-school totals: a later, additive follow-up (2027-01).
          !d.endsWith('_medschools_admit_cycle_totals') &&
          // The server-only Admit person-pseudonym table for the interview flows: a later, additive follow-up (2027-01).
          !d.endsWith('_medschools_person_events') &&
          !d.endsWith('_medschools_person_profile'),
      );
      for (const o of others) expect(mine > o, o).toBe(true);
    });
  });
  describe('school facts: institutional, sourced, no person', () => {
    it('is institutional data: no person column, no relation to User, not user-owned (nothing to erase)', () => {
      const fields = fieldsOf('medSchoolFact');
      expect(fields).toBeDefined();
      expect(fields!.some((f) => PERSON_LIKE.test(f) || f === 'userId' || /handle|post|author|member\b/i.test(f))).toBe(
        false,
      );
      expect(relationsOf('medSchoolFact').map((r) => r.target)).not.toContain('user');
      expect(USER_OWNED.has('medSchoolFact')).toBe(false);
    });

    it('pins its columns and its unique key', () => {
      expect(fieldsOf('medSchoolFact')).toEqual([
        'id',
        'schoolId',
        'program',
        'cycleYear',
        'kind',
        'valueNum',
        'valueText',
        'valueJson',
        'note',
        'source',
        'sourceUrl',
        'sourceLabel',
        'reportId',
        'page',
        'checkedOn',
      ]);
      expect(uniques('medSchoolFact')).toContainEqual(['schoolId', 'program', 'cycleYear', 'kind', 'source']);
      expect(enumOf('MedFactSource')).toEqual([
        'AAMC_MSAR_REPORT',
        'SCHOOL_PROFILE',
        'ADMIT',
        'SCHOOL_PAGE',
        'NIH_REPORTER',
      ]);
    });

    it('the migration is additive', () => {
      const dir = readdirSync('drizzle').find((d) => d.endsWith('_medschools_school_facts')) ?? '';
      const sql = readFileSync(`drizzle/${dir}/migration.sql`, 'utf8');
      expect(sql).toContain('CREATE TABLE "med_school_fact"');
      expect(sql).not.toMatch(/\bDROP\b|\bALTER TABLE "(?!med_school_fact)/i);
    });

    it('the Admit curriculum migration only adds the ADMIT enum value', () => {
      const dir = readdirSync('drizzle').find((d) => d.endsWith('_medschools_admit_curriculum')) ?? '';
      const sql = readFileSync(`drizzle/${dir}/migration.sql`, 'utf8')
        .split('\n')
        .filter((l) => !l.startsWith('--') && l.trim() !== '')
        .join(' ');
      expect(sql).toBe(`ALTER TYPE "MedFactSource" ADD VALUE 'ADMIT';`);
      expect(dir > '20261208090000_medschools_school_facts').toBe(true);
    });

    it('the MD-PhD migration only adds the SCHOOL_PAGE and NIH_REPORTER enum values', () => {
      const dir = readdirSync('drizzle').find((d) => d.endsWith('_medschools_mdphd_sources')) ?? '';
      const sql = readFileSync(`drizzle/${dir}/migration.sql`, 'utf8')
        .split('\n')
        .filter((l) => !l.startsWith('--') && l.trim() !== '')
        .join(' ');
      expect(sql).toBe(
        `ALTER TYPE "MedFactSource" ADD VALUE 'SCHOOL_PAGE'; ALTER TYPE "MedFactSource" ADD VALUE 'NIH_REPORTER';`,
      );
      expect(dir > '20261209090000_medschools_admit_curriculum').toBe(true);
    });

    it('the fact kinds a source may write are validated strings, and Admit rank is none of them', async () => {
      const { CURRICULUM_KIND_IDS, FACT_KIND_IDS, FACT_SOURCES } = await import('./school-facts');
      expect(FACT_SOURCES).toContain('ADMIT');
      expect(CURRICULUM_KIND_IDS).toEqual([
        'CURRICULUM_PRECLINICAL_GRADING',
        'CURRICULUM_PRECLINICAL_LENGTH',
        'CURRICULUM_CLERKSHIP_GRADING',
        'CURRICULUM_SHELF_EXAMS',
        'CURRICULUM_MSPE',
        'CURRICULUM_LECTURE_ATTENDANCE',
        'AOA_CHAPTER',
        'HOME_HOSPITALS',
      ]);
      for (const k of CURRICULUM_KIND_IDS) expect(FACT_KIND_IDS as string[]).not.toContain(k);
      expect(CURRICULUM_KIND_IDS.join(' ')).not.toMatch(/RANK/);
    });
  });
  describe('phase D: private applicant stats', () => {
    it('pins every column of the four stats models (nothing can be added silently)', () => {
      expect(fieldsOf('medApplicantProfile')).toEqual([
        'userId',
        'gpaCumulative',
        'gpaScience',
        'gpaPostbacc',
        'postbaccType',
        'gpaGraduate',
        'graduateType',
        'missions',
        'publications',
        'presentations',
        'onboardedAt',
        'createdAt',
        'updatedAt',
      ]);
      expect(columnOf('medApplicantProfile', 'missions')).toMatchObject({ type: 'text[]', default: [] });
      expect(fieldsOf('medMcatAttempt')).toEqual([
        'id',
        'profileId',
        'year',
        'month',
        'day',
        'total',
        'cpbs',
        'cars',
        'bbls',
        'psbb',
        'position',
      ]);
      expect(fieldsOf('medApplicantHours')).toEqual(['id', 'profileId', 'category', 'hours', 'note']);
      expect(fieldsOf('medApplicantActivity')).toEqual([
        'id',
        'profileId',
        'category',
        'title',
        'hours',
        'note',
        'position',
      ]);
    });

    it('only the profile carries userId; the children reach it through the profile and cascade', () => {
      for (const name of ['medMcatAttempt', 'medApplicantHours', 'medApplicantActivity']) {
        expect(fieldsOf(name), name).not.toContain('userId');
        expect(USER_OWNED.has(name)).toBe(false);
        expect(relationsOf(name), name).toContainEqual({
          name: 'profile',
          target: 'medApplicantProfile',
          many: false,
          fields: ['profileId'],
          to: ['userId'],
          onDelete: 'cascade',
        });
      }
      expect(relationsOf('medApplicantProfile').find((r) => r.name === 'user')).toMatchObject({
        target: 'user',
        fields: ['userId'],
        onDelete: 'cascade',
      });
    });

    it('home state stays on the preferences, not on the stats', () => {
      expect(fieldsOf('medApplicantProfile')!.some((f) => /state|residen/i.test(f))).toBe(false);
    });

    it('the migration creates the four tables and drops nothing', () => {
      const dir = readdirSync('drizzle').find((d) => d.endsWith('_medschools_applicant_stats'));
      expect(dir).toBeDefined();
      const sql = readFileSync(`drizzle/${dir}/migration.sql`, 'utf8');
      for (const t of ['med_applicant_profile', 'med_mcat_attempt', 'med_applicant_hours', 'med_applicant_activity']) {
        expect(sql).toContain(`CREATE TABLE "${t}"`);
      }
      expect(sql).not.toMatch(/\bDROP\b|\bALTER TABLE "med_(?!applicant|mcat)/i);
    });
  });
});
