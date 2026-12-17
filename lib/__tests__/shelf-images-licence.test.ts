import { describe, expect, it } from 'vitest';
import { classifyLicence } from '../../scripts/shelf-images/licence';

/** Licence strings as the sources' own APIs state them (Wikimedia `LicenseShortName`, Cleveland, NASA, LoC). */
const TABLE: [string, string, boolean, string][] = [
  ['wikimedia', 'Public domain', true, 'Public domain'],
  ['wikimedia', 'CC0', true, 'CC0 1.0'],
  ['wikimedia', 'CC0 1.0', true, 'CC0 1.0'],
  ['wikimedia', 'CC BY 2.0', true, 'CC BY 2.0'],
  ['wikimedia', 'CC BY 3.0', true, 'CC BY 3.0'],
  ['wikimedia', 'CC BY 4.0', true, 'CC BY 4.0'],
  ['wikimedia', 'CC-BY-4.0', true, 'CC BY 4.0'],
  ['wikimedia', 'Attribution', true, 'CC BY'],
  ['wikimedia', 'No restrictions', true, 'Public domain'],
  ['wikimedia', 'PD-US', true, 'Public domain'],
  ['wikimedia', 'Public domain (copyright expired)', true, 'Public domain'],
  ['wikimedia', 'CC BY-SA 4.0', false, ''],
  ['wikimedia', 'CC BY-SA 2.0', false, ''],
  ['wikimedia', 'CC BY-NC 4.0', false, ''],
  ['wikimedia', 'CC BY-ND 2.0', false, ''],
  ['wikimedia', 'CC BY-NC-SA 3.0', false, ''],
  ['wikimedia', 'GFDL', false, ''],
  ['wikimedia', 'GFDL 1.2', false, ''],
  ['wikimedia', 'Fair use', false, ''],
  ['wikimedia', 'Copyrighted free use', false, ''],
  ['wikimedia', 'All rights reserved', false, ''],
  ['wikimedia', '', false, ''],
  ['wikimedia', 'Some bespoke licence', false, ''],
  ['cleveland', 'CC0', true, 'CC0 1.0'],
  ['cleveland', 'Copyrighted', false, ''],
  ['nasa', 'NASA', true, 'NASA media (not copyrighted in the US)'],
  ['nasa', 'Copyright noted in record', false, ''],
  ['loc', 'No known restrictions. For information, see Farm Security Administration photographs', true, 'No known restrictions (Library of Congress)'],
  ['loc', 'Publication may be restricted. For information see: Rights and Restrictions', false, ''],
  // A source-specific string is not accepted from another source.
  ['wikimedia', 'NASA', false, ''],
  ['wikimedia', 'No known restrictions', false, ''],
];

describe('classifyLicence', () => {
  it.each(TABLE)('%s: "%s" -> accepted %s', (source, raw, ok, name) => {
    const v = classifyLicence(raw, source);
    expect(v.ok).toBe(ok);
    expect(v.use === 'refuse').toBe(!ok);
    if (ok) expect(v.name).toBe(name);
    else expect(v.reason).not.toBe('');
  });

  it('asks for credit on CC BY and on nothing else', () => {
    expect(classifyLicence('CC BY 4.0').use).toBe('credit');
    expect(classifyLicence('CC0').use).toBe('ship');
    expect(classifyLicence('Public domain').use).toBe('ship');
  });

  it('strips markup before reading', () => {
    expect(classifyLicence('<a href="x">CC BY-SA 4.0</a>').ok).toBe(false);
    expect(classifyLicence('<b>CC BY 4.0</b>').ok).toBe(true);
  });
});

describe('the Met source', () => {
  it('takes an object only when the record says it is public domain', async () => {
    const { metCandidate } = await import('../../scripts/shelf-images/sources');
    const base = { objectID: 451699, primaryImage: 'https://images.metmuseum.org/x.jpg', objectURL: 'https://www.metmuseum.org/art/collection/search/451699', artistDisplayName: 'Muhammad Zaman' };
    const ok = metCandidate({ ...base, isPublicDomain: true });
    expect(ok && classifyLicence(ok.licence, 'met').ok).toBe(true);
    const no = metCandidate({ ...base, isPublicDomain: false });
    expect(no && classifyLicence(no.licence, 'met').ok).toBe(false);
    expect(metCandidate({ ...base, primaryImage: '', isPublicDomain: true })).toBeNull();
  });
});

describe('the Art Institute of Chicago source', () => {
  it('takes an artwork only when the record says it is public domain, never asking IIIF to upscale', async () => {
    const { aicCandidate } = await import('../../scripts/shelf-images/sources');
    const base = { id: 145931, title: 'Little Woman Chandelier', image_id: 'abc', thumbnail: { width: 508, height: 768 } };
    const ok = aicCandidate({ ...base, is_public_domain: true });
    expect(ok && classifyLicence(ok.licence, 'aic').ok).toBe(true);
    expect(ok?.fileUrl).toBe('https://www.artic.edu/iiif/2/abc/full/508,/0/default.jpg');
    const no = aicCandidate({ ...base, is_public_domain: false });
    expect(no && classifyLicence(no.licence, 'aic').ok).toBe(false);
    expect(aicCandidate({ ...base, image_id: null, is_public_domain: true })).toBeNull();
  });
});

describe('owner-approved share-alike (SR5: ask, the owner decides)', () => {
  it('takes a plain CC BY-SA as a credit only with the approval', () => {
    expect(classifyLicence('CC BY-SA 3.0').ok).toBe(false);
    const v = classifyLicence('CC BY-SA 3.0', 'wikimedia', { ownerApprovedShareAlike: true });
    expect(v).toMatchObject({ ok: true, use: 'credit', name: 'CC BY-SA 3.0' });
    expect(classifyLicence('CC-BY-SA-2.0', 'wikimedia', { ownerApprovedShareAlike: true }).name).toBe('CC BY-SA 2.0');
  });
  it('never opens non-commercial, no-derivatives or copyleft', () => {
    for (const l of ['CC BY-NC-SA 3.0', 'CC BY-ND-SA 2.0', 'GFDL', 'CC BY-SA 3.0 and GFDL']) {
      expect(classifyLicence(l, 'wikimedia', { ownerApprovedShareAlike: true }).ok).toBe(false);
    }
  });
});
