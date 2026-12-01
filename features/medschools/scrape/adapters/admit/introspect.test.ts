import { describe, expect, it } from 'vitest';
import { parseIntrospection } from './introspect';

const scalar = (name: string) => ({ kind: 'SCALAR', name, ofType: null });
const schema = {
  queryType: {
    fields: [
      { name: 'other', type: { kind: 'OBJECT', name: 'Other', ofType: null } },
      {
        name: 'getCycleTrackProfileByUserId',
        type: { kind: 'NON_NULL', name: null, ofType: { kind: 'OBJECT', name: 'CycleTrackProfile', ofType: null } },
      },
    ],
  },
  types: [
    {
      name: 'CycleTrackProfile',
      kind: 'OBJECT',
      fields: [
        { name: 'gpa', type: scalar('Float') },
        { name: 'mcat', type: scalar('Int') },
        { name: 'major', type: { kind: 'NON_NULL', name: null, ofType: scalar('String') } },
        { name: 'md_phd', type: scalar('Boolean') },
        { name: 'display_name', type: scalar('String') },
        { name: 'user_id', type: { kind: 'NON_NULL', name: null, ofType: scalar('ID') } },
        { name: 'avatar_url', type: scalar('String') },
        {
          name: 'history',
          type: { kind: 'LIST', name: null, ofType: { kind: 'OBJECT', name: 'History', ofType: null } },
        },
        { name: 'education', type: { kind: 'OBJECT', name: 'Education', ofType: null } },
      ],
    },
  ],
};

describe('parseIntrospection', () => {
  it('lists the profile type fields, sorted, marking which can be configured and why not', () => {
    const out = parseIntrospection({ __schema: schema });
    expect(out.typeName).toBe('CycleTrackProfile');
    expect(out.fields.map((f) => [f.name, f.keep])).toEqual([
      ['avatar_url', false],
      ['display_name', false],
      ['education', false],
      ['gpa', true],
      ['history', false],
      ['major', true],
      ['mcat', true],
      ['md_phd', false],
      ['user_id', false],
    ]);
    const by = Object.fromEntries(out.fields.map((f) => [f.name, f]));
    expect(by.gpa).toMatchObject({ type: 'Float', kind: 'SCALAR', reason: null });
    expect(by.major).toMatchObject({ type: 'String', kind: 'SCALAR' });
    expect(by.user_id!.reason).toMatch(/identif/i);
    expect(by.education!.reason).toMatch(/sub-selection/i);
    expect(by.history!.reason).toMatch(/already/i);
    expect(by.history!.keep).toBe(false);
    expect(by.md_phd!.reason).toMatch(/already/i);
    // `auto` is what the worker reads without an owner: configurable and not sensitive.
    expect(out.fields.filter((f) => f.auto).map((f) => f.name)).toEqual(['gpa', 'major', 'mcat']);
  });

  it('a sensitive category is configurable by hand but never picked automatically', () => {
    const out = parseIntrospection({
      __schema: {
        queryType: {
          fields: [{ name: 'getCycleTrackProfileByUserId', type: { kind: 'OBJECT', name: 'P', ofType: null } }],
        },
        types: [
          {
            name: 'P',
            kind: 'OBJECT',
            fields: [
              { name: 'gpa', type: scalar('Float') },
              { name: 'ethnicity', type: scalar('String') },
            ],
          },
        ],
      },
    });
    const eth = out.fields.find((f) => f.name === 'ethnicity')!;
    expect(eth.keep).toBe(true);
    expect(eth.auto).toBe(false);
    expect(eth.reason).toMatch(/sensitive/i);
    expect(out.fields.find((f) => f.name === 'gpa')!.auto).toBe(true);
  });

  it('an unexpected or empty reply gives no type and no fields', () => {
    for (const bad of [null, {}, { __schema: null }, { __schema: { queryType: { fields: [] }, types: [] } }, 'x']) {
      expect(parseIntrospection(bad)).toEqual({ typeName: null, fields: [] });
    }
  });
});
