/**
 * Placeholder text and fake records. Both draw from a seeded generator, so the same seed gives
 * the same output (handy in tests and screenshots); with no seed each call is different.
 */

import { mulberry32 } from '@/lib/core/rng';

const WORDS =
  'lorem ipsum dolor sit amet consectetur adipiscing elit sed do eiusmod tempor incididunt ut labore et dolore magna aliqua enim ad minim veniam quis nostrud exercitation ullamco laboris nisi aliquip ex ea commodo consequat duis aute irure in reprehenderit voluptate velit esse cillum fugiat nulla pariatur excepteur sint occaecat cupidatat non proident sunt culpa qui officia deserunt mollit anim id est laborum'.split(' ');

export type RandomFn = () => number;

export const rngFor = (seed?: number): RandomFn => (seed === undefined ? Math.random : mulberry32(seed));

const pick = <T>(list: readonly T[], rand: RandomFn): T => list[Math.floor(rand() * list.length)] as T;
const cap = (s: string) => s.charAt(0).toUpperCase() + s.slice(1);

export function loremWords(count: number, rand: RandomFn = Math.random): string[] {
  const out: string[] = [];
  for (let i = 0; i < count; i++) out.push(pick(WORDS, rand));
  return out;
}

export function loremSentence(rand: RandomFn = Math.random): string {
  const length = 6 + Math.floor(rand() * 12);
  const words = loremWords(length, rand);
  // A comma or two inside longer sentences reads more like prose.
  if (length > 9) words[Math.floor(length / 2)] += ',';
  return `${cap(words.join(' '))}.`;
}

export function loremParagraph(rand: RandomFn = Math.random): string {
  const n = 3 + Math.floor(rand() * 4);
  return Array.from({ length: n }, () => loremSentence(rand)).join(' ');
}

export type LoremUnit = 'paragraphs' | 'sentences' | 'words';

/** `count` paragraphs, sentences or words. With `classic` the text opens with "Lorem ipsum dolor sit amet". */
export function lorem(unit: LoremUnit, count: number, classic: boolean, rand: RandomFn = Math.random): string {
  const n = Math.max(1, Math.min(500, Math.floor(count)));
  if (unit === 'words') {
    const words = loremWords(n, rand);
    if (classic) words.splice(0, Math.min(5, n), ...'lorem ipsum dolor sit amet'.split(' ').slice(0, Math.min(5, n)));
    return words.join(' ');
  }
  const out =
    unit === 'sentences'
      ? Array.from({ length: n }, () => loremSentence(rand)).join(' ')
      : Array.from({ length: n }, () => loremParagraph(rand)).join('\n\n');
  if (!classic) return out;
  // Swap the first five words (the first sentence is always longer than that) for the traditional opening.
  const words = out.split(' ');
  const tail = (words[4] ?? '').match(/[,.]+$/)?.[0] ?? '';
  words.splice(0, 5, 'Lorem', 'ipsum', 'dolor', 'sit', `amet${tail}`);
  return words.join(' ');
}

/* -------------------------------------------------------------------------- */
/* Fake records                                                               */
/* -------------------------------------------------------------------------- */

const FIRST = ['Ada', 'Grace', 'Alan', 'Linus', 'Margaret', 'Dennis', 'Barbara', 'Ken', 'Radia', 'Tim', 'Hedy', 'Claude', 'Katherine', 'Donald', 'Sophie', 'Vint', 'Edsger', 'Frances', 'Guido', 'Yukihiro', 'Anita', 'Bjarne', 'Lynn', 'Mae', 'Niklaus', 'Shafi', 'Jean', 'Ole', 'Maya', 'Omar'];
const LAST = ['Lovelace', 'Hopper', 'Turing', 'Torvalds', 'Hamilton', 'Ritchie', 'Liskov', 'Thompson', 'Perlman', 'Berners-Lee', 'Lamarr', 'Shannon', 'Johnson', 'Knuth', 'Wilson', 'Cerf', 'Dijkstra', 'Allen', 'van Rossum', 'Matsumoto', 'Borg', 'Stroustrup', 'Conway', 'Jemison', 'Wirth', 'Goldwasser', 'Sammet', 'Dahl', 'Angelou', 'Khan'];
const COMPANY = ['Northwind', 'Acme', 'Globex', 'Initech', 'Umbrella', 'Hooli', 'Stark', 'Wayne', 'Cyberdyne', 'Tyrell', 'Soylent', 'Vandelay', 'Pied Piper', 'Wonka', 'Oscorp'];
const SUFFIX = ['Labs', 'Group', 'Systems', 'Works', 'Partners', 'Industries', 'Co', 'Studio'];
const STREET = ['Oak', 'Maple', 'Cedar', 'Elm', 'Pine', 'Lake', 'Hill', 'Park', 'River', 'Sunset', 'Main', 'Church', 'Mill', 'Garden'];
const KIND = ['Street', 'Avenue', 'Road', 'Lane', 'Drive', 'Court', 'Way'];
const CITY = ['Springfield', 'Riverton', 'Fairview', 'Georgetown', 'Clinton', 'Salem', 'Madison', 'Franklin', 'Greenville', 'Bristol', 'Ashland', 'Oxford'];
const COUNTRY = ['Canada', 'Germany', 'Japan', 'Brazil', 'Kenya', 'Norway', 'India', 'Mexico', 'Spain', 'Australia', 'Egypt', 'Chile'];
const DOMAIN = ['example.com', 'example.org', 'example.net'];

export type FakeField =
  | 'id'
  | 'firstName'
  | 'lastName'
  | 'fullName'
  | 'email'
  | 'phone'
  | 'company'
  | 'address'
  | 'city'
  | 'country'
  | 'date'
  | 'number'
  | 'boolean';

export const FAKE_FIELDS: readonly FakeField[] = ['id', 'firstName', 'lastName', 'fullName', 'email', 'phone', 'company', 'address', 'city', 'country', 'date', 'number', 'boolean'];

const hex = (rand: RandomFn, n: number) => Array.from({ length: n }, () => Math.floor(rand() * 16).toString(16)).join('');
const slug = (s: string) => s.toLowerCase().replace(/[^a-z]+/g, '.').replace(/^\.|\.$/g, '');

export type FakeRecord = Record<string, string | number | boolean>;

export function fakeRecords(count: number, fields: readonly FakeField[], rand: RandomFn = Math.random): FakeRecord[] {
  const n = Math.max(1, Math.min(1000, Math.floor(count)));
  return Array.from({ length: n }, () => {
    const first = pick(FIRST, rand);
    const last = pick(LAST, rand);
    const record: FakeRecord = {};
    for (const field of fields) {
      switch (field) {
        case 'id':
          record.id = `${hex(rand, 8)}-${hex(rand, 4)}-4${hex(rand, 3)}-${'89ab'[Math.floor(rand() * 4)]}${hex(rand, 3)}-${hex(rand, 12)}`;
          break;
        case 'firstName':
          record.firstName = first;
          break;
        case 'lastName':
          record.lastName = last;
          break;
        case 'fullName':
          record.fullName = `${first} ${last}`;
          break;
        case 'email':
          record.email = `${slug(first)}.${slug(last)}${Math.floor(rand() * 90) + 10}@${pick(DOMAIN, rand)}`;
          break;
        case 'phone':
          record.phone = `+1 555 ${String(Math.floor(rand() * 900) + 100)} ${String(Math.floor(rand() * 9000) + 1000)}`;
          break;
        case 'company':
          record.company = `${pick(COMPANY, rand)} ${pick(SUFFIX, rand)}`;
          break;
        case 'address':
          record.address = `${Math.floor(rand() * 9000) + 100} ${pick(STREET, rand)} ${pick(KIND, rand)}`;
          break;
        case 'city':
          record.city = pick(CITY, rand);
          break;
        case 'country':
          record.country = pick(COUNTRY, rand);
          break;
        case 'date': {
          const ms = Date.UTC(2015, 0, 1) + Math.floor(rand() * (Date.UTC(2026, 11, 31) - Date.UTC(2015, 0, 1)));
          record.date = new Date(ms).toISOString().slice(0, 10);
          break;
        }
        case 'number':
          record.number = Math.floor(rand() * 10_000);
          break;
        case 'boolean':
          record.boolean = rand() < 0.5;
          break;
      }
    }
    return record;
  });
}
