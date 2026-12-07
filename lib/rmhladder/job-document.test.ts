import { describe, expect, it } from 'vitest';
import {
  ACCENT_COUNT,
  checkDigit,
  companyAccent,
  documentClass,
  entryChecks,
  guilloche,
  hash32,
  isOfficialFeed,
  machineZone,
  mrzText,
  seeded,
  stampTilt,
} from './job-document';

const FULL =
  'Verified because official lever API returned the posting, title matched "Analyst", page contained company name "Acme", location confirmed US (Boston, MA), apply mechanism present, requisition ID present, no expired/closed language detected.';

describe('entryChecks', () => {
  it('reads all seven clauses from a full evidence sentence', () => {
    const checks = entryChecks(FULL);
    expect(checks.map((c) => c.id)).toEqual(['sourced', 'title', 'company', 'location', 'apply', 'requisition', 'open']);
    expect(checks.every((c) => c.present)).toBe(true);
    expect(isOfficialFeed(FULL)).toBe(true);
  });
  it('marks a missing clause absent and reads a page fetch as sourced', () => {
    const checks = entryChecks('page returned HTTP 200, title matched "X", location confirmed US (A, B)');
    const present = Object.fromEntries(checks.map((c) => [c.id, c.present]));
    expect(present).toMatchObject({ sourced: true, title: true, location: true, company: false, apply: false, requisition: false, open: false });
    expect(isOfficialFeed('page returned HTTP 200')).toBe(false);
  });
  it('treats no evidence as nothing seen', () => {
    expect(entryChecks(null).some((c) => c.present)).toBe(false);
  });
});

describe('checkDigit (ICAO 9303)', () => {
  it('matches the specimen passport values', () => {
    // Doc 9303 specimen: document number L898902C3 has check digit 6; 740812 has 2; 120415 has 9.
    expect(checkDigit('L898902C3')).toBe(6);
    expect(checkDigit('740812')).toBe(2);
    expect(checkDigit('120415')).toBe(9);
  });
  it('counts the filler as zero', () => {
    expect(checkDigit('<<<<<<')).toBe(0);
  });
});

describe('mrzText', () => {
  it('uppercases, folds accents and fillers the rest', () => {
    expect(mrzText('Marlowe & Pryce')).toBe('MARLOWE<PRYCE');
    expect(mrzText('Société Générale')).toBe('SOCIETE<GENERALE');
  });
});

describe('machineZone', () => {
  const input = {
    jobId: 'cmxdiijbs000c7d7dwgjmzn9k',
    company: 'Marlowe & Pryce',
    title: 'Summer Analyst, Investment Banking',
    documentClass: 'S',
    posted: new Date('2026-10-31T00:00:00Z'),
    expires: new Date('2027-01-03T00:00:00Z'),
    confidence: 100,
    checks: entryChecks(FULL),
  };
  it('makes two lines of 44 characters in the machine alphabet', () => {
    const z = machineZone(input);
    expect(z.line1).toHaveLength(44);
    expect(z.line2).toHaveLength(44);
    expect(z.line1).toMatch(/^[A-Z0-9<]+$/);
    expect(z.line2).toMatch(/^[A-Z0-9<]+$/);
    expect(z.line1.startsWith('S<USA')).toBe(true);
  });
  it('carries the dates and real check digits', () => {
    const z = machineZone(input);
    expect(z.line2.slice(13, 19)).toBe('261031');
    expect(z.line2[19]).toBe(String(checkDigit('261031')));
    expect(z.line2.slice(21, 27)).toBe('270103');
    expect(z.line2[27]).toBe(String(checkDigit('270103')));
    const docNo = z.line2.slice(0, 9);
    expect(z.line2[9]).toBe(String(checkDigit(docNo)));
  });
  it('fills unknown dates and is deterministic', () => {
    const z = machineZone({ ...input, posted: null, expires: null });
    expect(z.line2.slice(13, 19)).toBe('<<<<<<');
    expect(machineZone(input)).toEqual(machineZone(input));
  });
});

describe('per-page variation', () => {
  it('picks a stable accent in range for a company, ignoring case and padding', () => {
    const a = companyAccent('Marlowe & Pryce');
    expect(a).toBeGreaterThanOrEqual(0);
    expect(a).toBeLessThan(ACCENT_COUNT);
    expect(companyAccent('  marlowe & pryce ')).toBe(a);
  });
  it('maps programme types to a class letter', () => {
    expect(documentClass('summer_analyst')).toBe('S');
    expect(documentClass('mba')).toBe('M');
    expect(documentClass(null)).toBe('X');
    expect(documentClass('something_else')).toBe('X');
  });
  it('hashes and seeds deterministically', () => {
    expect(hash32('abc')).toBe(hash32('abc'));
    expect(hash32('abc')).not.toBe(hash32('abd'));
    const a = seeded(7);
    const b = seeded(7);
    expect([a(), a(), a()]).toEqual([b(), b(), b()]);
  });
  it('draws a closed rosette and tilts stamps within five degrees', () => {
    const r = guilloche(hash32('job-1'));
    expect(r.d.startsWith('M')).toBe(true);
    expect(r.d.endsWith('Z')).toBe(true);
    expect(r.copies).toBeGreaterThanOrEqual(12);
    for (let i = 0; i < 7; i++) expect(Math.abs(stampTilt(42, i))).toBeLessThanOrEqual(5);
    expect(stampTilt(42, 3)).toBe(stampTilt(42, 3));
  });
});
