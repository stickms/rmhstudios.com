import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { LOCALES } from './config';
import {
  adoptPaidTranslations,
  applyTranslationMemory,
  batchKeys,
  corrected,
  dedupeTodo,
  localeSource,
  parseModelJson,
  hasStrayScript,
  isModelTalking,
  planCatalogTranslations,
  pluralCategories,
  settleCatalog,
  translationMemory,
  validateTranslationBatch,
  type Catalog,
} from './diff';

describe('merge translation spending', () => {
  it('does not mistake separately parsed legacy nested catalogs for English edits', () => {
    const legacy = JSON.stringify({
      bums: {
        title: 'Bums Rush',
      },
    });
    const plan = planCatalogTranslations({
      locale: 'fr',
      source: JSON.parse(legacy) as Catalog,
      previousSource: JSON.parse(legacy) as Catalog,
      target: {},
      sources: {},
    });
    expect(plan.todo).toEqual([]);
  });

  it('translates new strings without paying for the historical backlog', () => {
    const plan = planCatalogTranslations({
      locale: 'fr',
      source: {
        old: 'Old',
        added: 'New',
      },
      previousSource: {
        old: 'Old',
      },
      target: {},
      sources: {},
    });
    expect(plan.todo).toEqual(['added']);
  });

  it('updates changed English even when the old catalog has no source metadata', () => {
    const plan = planCatalogTranslations({
      locale: 'fr',
      source: {
        greeting: 'Good evening',
      },
      previousSource: {
        greeting: 'Good morning',
      },
      target: {
        greeting: 'Bonjour',
      },
      sources: {},
    });
    expect(plan.todo).toEqual(['greeting']);
  });

  const pending = {
    locale: 'fr',
    source: {
      added: 'New',
    },
    previousSource: {},
    target: {},
    sources: {},
    pendingTarget: {
      added: 'Nouveau',
    },
    pendingSources: {
      added: 'New',
    },
  };

  it('reuses an unmerged translation without another model call', () => {
    const plan = planCatalogTranslations(pending);
    expect(plan.todo).toEqual([]);
    expect(plan.target).toEqual({
      added: 'Nouveau',
    });
    expect(plan.sources).toEqual({
      added: 'New',
    });
  });

  it('does not reuse a paid translation after its English changes again', () => {
    const plan = planCatalogTranslations({
      ...pending,
      source: {
        added: 'Latest',
      },
    });
    expect(plan.todo).toEqual(['added']);
    expect(plan.target).toEqual({});
  });

  it('preserves a human correction merged while the translation PR is pending', () => {
    const plan = planCatalogTranslations({
      ...pending,
      target: {
        added: 'Nouvelle',
      },
      sources: {
        added: 'New',
      },
    });
    expect(plan.todo).toEqual([]);
    expect(plan.target).toEqual({
      added: 'Nouvelle',
    });
  });

  it('keeps previous pending namespaces when a later merge changes another namespace', () => {
    const plan = planCatalogTranslations({
      ...pending,
      previousSource: pending.source,
    });
    expect(plan.todo).toEqual([]);
    expect(plan.target).toEqual(pending.pendingTarget);
  });

  it('does not pay again when the translation landed in the English merge itself', () => {
    const plan = planCatalogTranslations({
      ...pending,
      pendingTarget: undefined,
      pendingSources: undefined,
      target: {
        added: 'Nouveau',
      },
      sources: {
        added: 'New',
      },
    });
    expect(plan.todo).toEqual([]);
  });

  it('copies strings with nothing to translate instead of paying for them', () => {
    const plan = planCatalogTranslations({
      locale: 'fr',
      source: {
        rank: '10',
        ratio: '{{done}}/{{total}}',
        none: '—',
        label: '{{count}} items',
      },
      previousSource: {},
      target: {},
      sources: {},
    });
    expect(plan.todo).toEqual(['label']);
    expect(plan.target).toEqual({
      rank: '10',
      ratio: '{{done}}/{{total}}',
      none: '—',
    });
    expect(plan.sources).toEqual(plan.target);
  });

  it('rejects incomplete responses instead of treating English fallback as translated', () => {
    const entries = {
      a: 'Hello',
      b: 'Goodbye',
    };
    for (const response of [
      null,
      [],
      {},
      {
        a: 'Bonjour',
      },
      {
        a: 'Bonjour',
        b: ' ',
      },
    ]) {
      expect(() => validateTranslationBatch('fr', entries, response)).toThrow();
    }
    expect(
      validateTranslationBatch('fr', entries, {
        a: 'Bonjour',
        b: 'Au revoir',
      }),
    ).toEqual({
      a: 'Bonjour',
      b: 'Au revoir',
    });
  });

  it('neither saves nor keeps what the model said instead of translating', () => {
    const refusal = 'أنا آسف، لا يمكنني معالجة هذا الطلب.';
    for (const [english, text] of [
      ['Discard', refusal],
      ['Discard', '抱歉，我无法处理这个请求。'],
      ['Illegal content', '抱歉，我无法处理涉及非法内容的请求。请提出其他合规的问题。'],
      ['T', 'مرحبًا! كيف يمكنني مساعدتك اليوم؟'],
      ['Auto-generate CLAUDE.md', '# CLAUDE.md\n\n## 概述'],
    ] as const)
      expect(isModelTalking(english, text), text).toBe(true);
    for (const [english, text] of [
      ['Discard', 'تجاهل'],
      ['OK', 'Compris, on continue'],
      ['Sorry, I can’t find that page', 'Lo siento, no puedo encontrar esa página'],
    ] as const)
      expect(isModelTalking(english, text), text).toBe(false);

    expect(validateTranslationBatch('ar', { a: 'Hello', b: 'Discard' }, { a: 'مرحبا', b: refusal })).toEqual({
      a: 'مرحبا',
    });
    const source = { a: 'Hello', b: 'Discard' };
    const plan = planCatalogTranslations({ locale: 'ar', source, target: { a: 'مرحبا', b: refusal }, sources: source });
    expect([plan.todo, plan.target]).toEqual([['b'], { a: 'مرحبا' }]);
  });

  it('asks again for a word that came back in another language’s letters', () => {
    for (const [locale, english, text] of [
      ['ar', 'Melee', '近战'],
      ['ru', 'Share card', 'Карточка для分享'],
      ['zh', 'Melee', 'ближний бой'],
    ] as const)
      expect(hasStrayScript(locale, english, text), text).toBe(true);
    for (const [locale, english, text] of [
      ['zh', 'Melee', '近战'],
      ['ja', 'Share card', 'シェアカード 分享'],
      ['es', 'Learn 漢字', 'Aprende 漢字'],
      ['ru', 'RMH Music', 'RMH Music'],
    ] as const)
      expect(hasStrayScript(locale, english, text), text).toBe(false);

    const source = { a: 'Melee' };
    expect(validateTranslationBatch('ar', source, { a: '近战' })).toEqual({});
    expect(planCatalogTranslations({ locale: 'ar', source, target: { a: '近战' }, sources: source }).todo).toEqual([
      'a',
    ]);
  });
});

describe('paying for a string at most once', () => {
  it('adopts a paid translation over a stale one, but never over a current one', () => {
    const source: Catalog = {
      stale: 'Play again',
      fresh: 'Quit',
      missing: 'Save',
    };
    const target: Catalog = {
      stale: 'Jouer',
      fresh: 'Quitter (corrigé)',
    };
    const sources: Catalog = {
      stale: 'Play',
      fresh: 'Quit',
    };
    const adopted = adoptPaidTranslations({
      locale: 'fr',
      source,
      target,
      sources,
      paidTarget: {
        stale: 'Rejouer',
        fresh: 'Quitter',
        missing: 'Enregistrer',
      },
      paidSources: {
        stale: 'Play again',
        fresh: 'Quit',
        missing: 'Save',
      },
    });
    expect(adopted).toBe(2);
    expect(target).toEqual({
      stale: 'Rejouer',
      fresh: 'Quitter (corrigé)',
      missing: 'Enregistrer',
    });
    expect(sources).toEqual({
      stale: 'Play again',
      fresh: 'Quit',
      missing: 'Save',
    });
  });

  it('never adopts a translation of English that has since changed', () => {
    const target: Catalog = {};
    const sources: Catalog = {};
    adoptPaidTranslations({
      locale: 'fr',
      source: {
        a: 'New wording',
      },
      target,
      sources,
      paidTarget: {
        a: 'Ancien texte',
      },
      paidSources: {
        a: 'Old wording',
      },
    });
    expect(target).toEqual({});
  });

  it('keeps a legacy translation that has no record', () => {
    const target: Catalog = { legacy: 'Quitter' };
    adoptPaidTranslations({
      locale: 'fr',
      source: { legacy: 'Quit' },
      target,
      sources: {},
      paidTarget: { legacy: 'Sortir' },
      paidSources: { legacy: 'Quit' },
    });
    expect(target).toEqual({ legacy: 'Quitter' });
  });

  it('copies a string already translated elsewhere in the locale instead of sending it', () => {
    const done = {
      source: {
        cancel: 'Cancel',
      },
      target: {
        cancel: 'Annuler',
      },
      sources: {
        cancel: 'Cancel',
      },
      todo: [] as string[],
    };
    const stale = {
      source: {
        cancel: 'Cancel',
      },
      target: {
        cancel: 'Abandonner',
      },
      sources: {
        cancel: 'Abort',
      },
      todo: [] as string[],
    };
    const next = {
      source: {
        cancel: 'Cancel',
        back: 'Back',
        menu: 'Main menu',
      },
      target: {
        menu: 'Main menu',
      } as Catalog,
      sources: {} as Catalog,
      todo: ['cancel', 'back'],
    };
    const memory = translationMemory([done, stale, next]);
    expect([...memory.values()]).toEqual(['Annuler']);
    expect(applyTranslationMemory([done, next], memory)).toBe(1);
    expect(next.todo).toEqual(['back']);
    expect(next.target).toEqual({
      cancel: 'Annuler',
      menu: 'Main menu',
    });
    expect(next.sources).toEqual({
      cancel: 'Cancel',
    });
  });

  it('asks for a copy of the English with no record, and only once', () => {
    const source: Catalog = { copy: 'Main menu', name: 'RMH Music', rank: '10', legacy: 'Quit' };
    const old: Catalog = { copy: 'Main menu', name: 'RMH Music', rank: '10', legacy: 'Quitter' };
    const plan = planCatalogTranslations({ locale: 'fr', source, target: old, sources: {} });
    expect(plan.todo).toEqual(['copy', 'name']);
    expect(plan.target).toEqual({ rank: '10', legacy: 'Quitter' });

    // Answered, a name reads like the English and has its record: it is not asked for again.
    const target: Catalog = { ...plan.target, copy: 'Menu principal', name: 'RMH Music' };
    const sources: Catalog = { copy: 'Main menu', name: 'RMH Music' };
    expect(planCatalogTranslations({ locale: 'fr', source, target, sources }).todo).toEqual([]);
  });

  it('sends each distinct English string once per locale', () => {
    const a = {
      source: {
        save: 'Save',
        quit: 'Quit',
      },
      target: {},
      sources: {},
      todo: ['save', 'quit'],
    };
    const b = {
      source: {
        store: 'Save',
        title: 'Title',
      },
      target: {},
      sources: {},
      todo: ['store', 'title'],
    };
    const followers = dedupeTodo([a, b]);
    expect(a.todo).toEqual(['save', 'quit']);
    expect(b.todo).toEqual(['title']);
    expect(followers).toEqual([
      {
        plan: b,
        key: 'store',
        ownerPlan: a,
        ownerKey: 'save',
      },
    ]);
  });
});

describe('plural forms per language', () => {
  const english: Catalog = {
    items_one: '{{count}} item',
    items_other: '{{count}} items',
    title: 'Title',
  };

  it('asks for exactly the CLDR categories the language uses', () => {
    expect(Object.keys(localeSource(english, pluralCategories('ja'))).sort()).toEqual(['items_other', 'title']);
    expect(localeSource(english, pluralCategories('ru'))).toEqual({
      title: 'Title',
      items_few: '{{count}} items',
      items_many: '{{count}} items',
      items_one: '{{count}} item',
      items_other: '{{count}} items',
    });
  });

  it('never shares a translation between plural forms with the same English', () => {
    const ru = {
      source: localeSource(english, pluralCategories('ru')),
      target: {},
      sources: {},
      todo: ['items_few', 'items_many', 'items_other'],
    };
    const again = {
      source: {
        more_many: '{{count}} items',
      },
      target: {},
      sources: {},
      todo: ['more_many'],
    };
    const followers = dedupeTodo([ru, again]);
    expect(ru.todo).toEqual(['items_few', 'items_many', 'items_other']);
    expect(followers.map((f) => [f.key, f.ownerKey])).toEqual([['more_many', 'items_many']]);
  });

  const settle = (over: Partial<Parameters<typeof settleCatalog>[0]>) => {
    const categories = pluralCategories('ru');
    const args = {
      english,
      source: localeSource(english, categories),
      categories,
      target: {} as Catalog,
      sources: {} as Catalog,
      existed: true,
      paid: false,
      ...over,
    };
    return {
      write: settleCatalog(args),
      target: args.target,
    };
  };

  it('drops a plural group that free work filled only partly', () => {
    const { write, target } = settle({
      target: {
        title: 'Заголовок',
        items_one: '{{count}} предмет',
        items_other: '{{count}} предметов',
      },
    });
    expect(write).toBe(true);
    expect(target).toEqual({
      title: 'Заголовок',
    });
  });

  it('drops a half-filled group even from paid output or an older catalog', () => {
    expect(
      settle({
        paid: true,
        target: {
          items_one: 'a',
          items_other: 'b',
        },
      }).target,
    ).toEqual({});
    const whole = {
      items_one: 'a',
      items_few: 'b',
      items_many: 'c',
      items_other: 'd',
    };
    expect(
      settle({
        paid: true,
        target: {
          ...whole,
        },
      }).target,
    ).toEqual(whole);
  });

  it('a paid run may start a new file even when part of it failed', () => {
    expect(
      settle({
        paid: true,
        existed: false,
        target: {
          title: 'Заголовок',
        },
      }).write,
    ).toBe(true);
  });

  it('removes forms the language does not use', () => {
    const categories = pluralCategories('ja');
    const target: Catalog = {
      items_one: '{{count}}個',
      items_other: '{{count}}個',
    };
    settleCatalog({
      english,
      source: localeSource(english, categories),
      categories,
      target,
      sources: {},
      existed: true,
      paid: false,
    });
    expect(target).toEqual({
      items_other: '{{count}}個',
    });
  });

  it('prunes keys English no longer has', () => {
    const { target } = settle({
      target: {
        title: 'Заголовок',
        gone: 'Удалено',
      },
    });
    expect(target).toEqual({
      title: 'Заголовок',
    });
  });

  it('does not start a namespace file that free work cannot complete', () => {
    expect(
      settle({
        existed: false,
        target: {
          title: 'Заголовок',
        },
      }).write,
    ).toBe(false);
  });
});

describe('talking to the model', () => {
  it('never splits a plural group across batches', () => {
    const todo = ['a', 'n_zero', 'n_one', 'n_two', 'n_few', 'n_many', 'n_other', 'b', 'c'];
    const batches = batchKeys(todo, 4);
    expect(batches).toEqual([['a'], ['n_zero', 'n_one', 'n_two', 'n_few', 'n_many', 'n_other'], ['b', 'c']]);
    expect(batches.flat().sort()).toEqual([...todo].sort());
  });

  it('reads the first JSON object even with a fence or trailing text', () => {
    expect(parseModelJson('{"a":"x"}')).toEqual({
      a: 'x',
    });
    expect(parseModelJson('{"a":"}{ \\"q\\" }"} {"b":"y"}')).toEqual({
      a: '}{ "q" }',
    });
    expect(parseModelJson('Here you go:\n{"a":"x"}\nDone.')).toEqual({
      a: 'x',
    });
    expect(() => parseModelJson('no json')).toThrow();
    expect(() => parseModelJson('{"a":"x"')).toThrow();
  });
});

describe("an editor's corrections", () => {
  const corrections = { Close: { قريب: 'إغلاق', Close: 'إغلاق' }, 'feed:post': { بريد: 'نشر' } };
  const plan = (target: Record<string, string>, sources: Record<string, string> = {}) =>
    planCatalogTranslations({
      locale: 'ar',
      ns: 'feed',
      source: { close: 'Close', shut: 'Close', post: 'Post', kind: 'Post' },
      target,
      sources,
      corrections,
    });

  it('are put over the wrong word wherever it stands, or only in the place they name', () => {
    const { target, sources, todo } = plan({ close: 'قريب', shut: 'Close', post: 'بريد', kind: 'بريد' });
    expect(target).toEqual({ close: 'إغلاق', shut: 'إغلاق', post: 'نشر', kind: 'بريد' });
    expect(sources.close).toBe('Close');
    expect(todo).toEqual([]);
  });

  it('leave a right word and one of an older English alone', () => {
    const { target, todo } = plan({ close: 'إغلاق', shut: 'قريب', post: 'نشر', kind: 'نشر' }, { shut: 'Shut' });
    expect(target.close).toBe('إغلاق');
    expect(target.shut).toBe('قريب');
    expect(todo).toEqual(['shut']);
  });

  it("are put over the model's next answer too", () => {
    expect(corrected(corrections, 'feed:shut', 'Close', 'قريب')).toBe('إغلاق');
    expect(corrected(corrections, 'site:post', 'Post', 'بريد')).toBe('بريد');
    expect(corrected(corrections, 'site:constructor', 'constructor', 'x')).toBe('x');
  });

  it('are written for shipped languages, change something, and keep every placeholder', () => {
    const holes = (text: string) => (text.match(/\{\{[^}]*\}\}/g) ?? []).sort().join();
    const english = (by: string) => {
      const [, ns, key] = /^([\w-]+):(.+)$/.exec(by) ?? [];
      const file = `locales/en/${ns}.json`;
      const said = ns && existsSync(file) ? JSON.parse(readFileSync(file, 'utf8')) : {};
      // Another language's plural forms are translated from English's `_other`.
      return String(said[key!] ?? said[`${key?.replace(/_[a-z]+$/, '')}_other`] ?? by);
    };
    const files = readdirSync('lib/i18n/corrections');
    expect(files.sort()).toEqual(
      LOCALES.filter((l) => l !== 'en')
        .map((l) => `${l}.json`)
        .sort(),
    );
    for (const file of files) {
      const all: Record<string, Record<string, string>> = JSON.parse(
        readFileSync(`lib/i18n/corrections/${file}`, 'utf8'),
      );
      for (const [by, words] of Object.entries(all))
        for (const [wrong, right] of Object.entries(words)) {
          const where = `${file}: ${by}: ${wrong}`;
          expect(right.trim(), where).not.toBe('');
          expect(right, where).not.toBe(wrong);
          expect(words[right], `${where}: its correction is corrected again`).toBeUndefined();
          expect(holes(right), where).toBe(holes(english(by)));
          expect(validateTranslationBatch(file.slice(0, -5), { a: 'x'.repeat(30) }, { a: right }), where).toEqual({
            a: right,
          });
        }
    }
  });
});
