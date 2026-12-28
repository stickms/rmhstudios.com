import { describe, expect, it } from 'vitest';
import { resolve } from 'node:path';
import { forbidInTypes, omittedFields, parseOmitted } from '../../scripts/prisma/generate-client.mjs';
import { modelsReachedBy, parseSchema, readSchema, sliceSchema } from '../../scripts/prisma/schema-slice.mjs';

const SOURCE = `
generator client {
  provider = "prisma-client-js"
}

model User {
  id       String    @id
  posts    Post[]    @relation("Author")
  likes    Like[]
  sessions Session[]
}

model Post {
  id       String @id
  authorId String
  // the writer
  author   User   @relation("Author", fields: [authorId], references: [id])
  likes    Like[]
  kind     Kind
}

model Like {
  id     String @id
  postId String
  userId String
  post   Post   @relation(fields: [postId], references: [id])
  user   User   @relation(fields: [userId], references: [id])
}

model Session {
  id     String @id
  userId String
  user   User   @relation(fields: [userId], references: [id])
}

enum Kind {
  A
  B
}
`;
const schema = parseSchema(SOURCE);
const reached = (code: string) => [...modelsReachedBy(code, schema)].sort();

describe('modelsReachedBy', () => {
  it('finds an accessor whatever the client is called, and however it is read', () => {
    expect(reached('tx.session.findMany()')).toEqual(['Session']);
    expect(reached('this.db?.session.findMany()')).toEqual(['Session']);
    expect(reached('client["session"].findMany()')).toEqual(['Session']);
  });

  it('follows relations named in a query, nested ones included', () => {
    expect(reached('db.post.findMany({ include: { likes: { include: { user: true } } } })')).toEqual(['Like', 'Post', 'User']);
    expect(reached('const likes = true; db.post.findMany({ include: { likes } })')).toEqual(['Like', 'Post']);
  });

  it('leaves out what is never named', () => {
    expect(reached('db.user.findFirst({ where: { id } })')).toEqual(['User']);
  });
});

describe('sliceSchema', () => {
  it('drops a relation to a missing model and keeps its foreign key', () => {
    const slice = sliceSchema(schema, { keep: new Set(['Post', 'Like']) });
    expect(slice).toContain('generator client');
    expect(slice).toContain('authorId String');
    expect(slice).not.toMatch(/\bauthor +User/);
    expect(slice).toMatch(/post +Post +@relation/);
    expect(slice).not.toContain('model User');
    expect(slice).toContain('enum Kind');
  });

  it('keeps everything when nothing is asked to go', () => {
    expect(parseSchema(sliceSchema(schema))).toEqual(schema);
  });

  it('reads every model of the real schema', () => {
    const real = parseSchema(readSchema(resolve(__dirname, '../../prisma/schema')));
    expect(real.models.size).toBeGreaterThan(600);
    expect(real.models.get('User')?.relations.length).toBeGreaterThan(400);
    // Every relation has its other side, so slicing by model can never leave half of one.
    for (const model of real.models.values())
      for (const field of model.relations)
        expect(real.models.get(field.type)?.relations.some((back) => back.type === model.name), `${model.name}.${field.name}`).toBe(true);
  });
});

describe('the relations left out of the client', () => {
  it('takes both sides of a listed relation, matching a named one by its name', () => {
    expect([...omittedFields(schema, parseOmitted('# why\nPost.author # note\n\nSession.user\n'))].sort()).toEqual([
      'Post.author',
      'Session.user',
      'User.posts',
      'User.sessions',
    ]);
  });

  it('fails on a line that names no relation, so the list cannot go stale', () => {
    expect(() => omittedFields(schema, ['Post.writer'])).toThrow(/Post\.writer is not a relation/);
  });

  it('makes a left-out relation a type error in every query type of its own model only', () => {
    const types = [
      '  export type PostInclude<ExtArgs = X> = {',
      '    likes?: boolean',
      '  }',
      '  export type PostSelect<ExtArgs = X> = $Extensions.GetSelect<{',
      '  export type PostWhereInput = {',
      '  export type PostOrderByWithAggregationInput = {',
      '  export type LikeInclude<ExtArgs = X> = {',
    ].join('\n');
    const forbidden = forbidInTypes(types, new Set(['Post.author']));
    expect(forbidden.match(/author\?: never/g)).toHaveLength(3);
    expect(forbidden.split('LikeInclude')[1]).not.toContain('author');
  });
});
