/**
 * Sign in with RMH Studios: the tables of `@better-auth/oauth-provider` and of Better Auth's `jwt` plugin (the keys ID
 * tokens are signed with). The plugins read and write them through the adapter, so names and types follow theirs.
 * The site itself only reads tokens (`lib/auth/oauth-token.server.ts`) and lists or ends grants
 * (`lib/auth/oauth-grants.server.ts`). Tokens are stored as hashes. docs/hosted-worlds.md
 */
import { sql } from 'drizzle-orm';
import {
  boolean,
  foreignKey,
  index,
  integer,
  jsonb,
  pgTable,
  type PgTableExtraConfigValue,
  primaryKey,
  text,
  timestamp,
  uniqueIndex,
} from 'drizzle-orm/pg-core';
import { session, user } from './auth';
import { cuid, type JsonValue } from './columns';

const at = () => timestamp({ precision: 3 });

export const jwks = pgTable(
  'jwks',
  {
    id: text().notNull().$defaultFn(cuid),
    publicKey: text().notNull(),
    privateKey: text().notNull(),
    createdAt: at()
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    expiresAt: at(),
    alg: text(),
    crv: text(),
  },
  (t): PgTableExtraConfigValue[] => [primaryKey({ name: 'jwks_pkey', columns: [t.id] })],
);

export const oauthClient = pgTable(
  'oauth_client',
  {
    id: text().notNull().$defaultFn(cuid),
    clientId: text().notNull(),
    clientSecret: text(),
    clientDiscoveryId: text(),
    disabled: boolean().default(false),
    skipConsent: boolean(),
    enableEndSession: boolean(),
    subjectType: text(),
    scopes: text().array(),
    clientCredentialsScopes: text().array(),
    userId: text(),
    createdAt: at(),
    updatedAt: at(),
    name: text(),
    uri: text(),
    icon: text(),
    contacts: text().array(),
    tos: text(),
    policy: text(),
    softwareId: text(),
    softwareVersion: text(),
    softwareStatement: text(),
    redirectUris: text().array().notNull(),
    postLogoutRedirectUris: text().array(),
    backchannelLogoutUri: text(),
    backchannelLogoutSessionRequired: boolean(),
    tokenEndpointAuthMethod: text(),
    applicationType: text(),
    jwks: text(),
    jwksUri: text(),
    grantTypes: text().array(),
    responseTypes: text().array(),
    requirePKCE: boolean(),
    dpopBoundAccessTokens: boolean().default(false),
    referenceId: text(),
    metadata: jsonb().$type<JsonValue>(),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'oauth_client_pkey', columns: [t.id] }),
    uniqueIndex('oauth_client_clientId_key').on(t.clientId),
    index('oauth_client_userId_idx').on(t.userId),
    foreignKey({ name: 'oauth_client_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const oauthResource = pgTable(
  'oauth_resource',
  {
    id: text().notNull().$defaultFn(cuid),
    identifier: text().notNull(),
    name: text().notNull(),
    accessTokenTtl: integer(),
    refreshTokenTtl: integer(),
    signingAlgorithm: text(),
    signingKeyId: text(),
    allowedScopes: text().array(),
    customClaims: jsonb().$type<JsonValue>(),
    dpopBoundAccessTokensRequired: boolean().default(false),
    disabled: boolean().default(false),
    createdAt: at(),
    updatedAt: at(),
    policyVersion: integer().default(1),
    metadata: jsonb().$type<JsonValue>(),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'oauth_resource_pkey', columns: [t.id] }),
    uniqueIndex('oauth_resource_identifier_key').on(t.identifier),
  ],
);

export const oauthClientResource = pgTable(
  'oauth_client_resource',
  {
    id: text().notNull().$defaultFn(cuid),
    clientId: text().notNull(),
    resourceId: text().notNull(),
    metadata: jsonb().$type<JsonValue>(),
    createdAt: at(),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'oauth_client_resource_pkey', columns: [t.id] }),
    uniqueIndex('oauth_client_resource_clientId_resourceId_key').on(t.clientId, t.resourceId),
    index('oauth_client_resource_resourceId_idx').on(t.resourceId),
    foreignKey({
      name: 'oauth_client_resource_clientId_fkey',
      columns: [t.clientId],
      foreignColumns: [oauthClient.clientId],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({
      name: 'oauth_client_resource_resourceId_fkey',
      columns: [t.resourceId],
      foreignColumns: [oauthResource.identifier],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const oauthRefreshToken = pgTable(
  'oauth_refresh_token',
  {
    id: text().notNull().$defaultFn(cuid),
    token: text().notNull(),
    clientId: text().notNull(),
    sessionId: text(),
    userId: text().notNull(),
    referenceId: text(),
    authorizationCodeId: text(),
    resources: text().array(),
    requestedUserInfoClaims: text().array(),
    expiresAt: at().notNull(),
    createdAt: at().notNull(),
    revoked: at(),
    rotatedAt: at(),
    rotationReplayResponse: text(),
    rotationReplayExpiresAt: at(),
    authTime: at(),
    confirmation: jsonb().$type<JsonValue>(),
    scopes: text().array().notNull(),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'oauth_refresh_token_pkey', columns: [t.id] }),
    uniqueIndex('oauth_refresh_token_token_key').on(t.token),
    index('oauth_refresh_token_clientId_idx').on(t.clientId),
    index('oauth_refresh_token_sessionId_idx').on(t.sessionId),
    index('oauth_refresh_token_userId_idx').on(t.userId),
    index('oauth_refresh_token_authorizationCodeId_idx').on(t.authorizationCodeId),
    foreignKey({
      name: 'oauth_refresh_token_clientId_fkey',
      columns: [t.clientId],
      foreignColumns: [oauthClient.clientId],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({
      name: 'oauth_refresh_token_sessionId_fkey',
      columns: [t.sessionId],
      foreignColumns: [session.id],
    })
      .onDelete('set null')
      .onUpdate('cascade'),
    foreignKey({ name: 'oauth_refresh_token_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const oauthAccessToken = pgTable(
  'oauth_access_token',
  {
    id: text().notNull().$defaultFn(cuid),
    token: text().notNull(),
    clientId: text().notNull(),
    sessionId: text(),
    userId: text(),
    referenceId: text(),
    authorizationCodeId: text(),
    resources: text().array(),
    requestedUserInfoClaims: text().array(),
    refreshId: text(),
    expiresAt: at().notNull(),
    createdAt: at().notNull(),
    revoked: at(),
    confirmation: jsonb().$type<JsonValue>(),
    scopes: text().array().notNull(),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'oauth_access_token_pkey', columns: [t.id] }),
    uniqueIndex('oauth_access_token_token_key').on(t.token),
    index('oauth_access_token_clientId_idx').on(t.clientId),
    index('oauth_access_token_sessionId_idx').on(t.sessionId),
    index('oauth_access_token_userId_idx').on(t.userId),
    index('oauth_access_token_authorizationCodeId_idx').on(t.authorizationCodeId),
    index('oauth_access_token_refreshId_idx').on(t.refreshId),
    foreignKey({
      name: 'oauth_access_token_clientId_fkey',
      columns: [t.clientId],
      foreignColumns: [oauthClient.clientId],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({
      name: 'oauth_access_token_sessionId_fkey',
      columns: [t.sessionId],
      foreignColumns: [session.id],
    })
      .onDelete('set null')
      .onUpdate('cascade'),
    foreignKey({ name: 'oauth_access_token_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({
      name: 'oauth_access_token_refreshId_fkey',
      columns: [t.refreshId],
      foreignColumns: [oauthRefreshToken.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const oauthConsent = pgTable(
  'oauth_consent',
  {
    id: text().notNull().$defaultFn(cuid),
    clientId: text().notNull(),
    userId: text(),
    referenceId: text(),
    resources: text().array(),
    requestedUserInfoClaims: text().array(),
    scopes: text().array().notNull(),
    createdAt: at().notNull(),
    updatedAt: at().notNull(),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'oauth_consent_pkey', columns: [t.id] }),
    index('oauth_consent_clientId_idx').on(t.clientId),
    index('oauth_consent_userId_idx').on(t.userId),
    foreignKey({
      name: 'oauth_consent_clientId_fkey',
      columns: [t.clientId],
      foreignColumns: [oauthClient.clientId],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'oauth_consent_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const oauthClientAssertion = pgTable(
  'oauth_client_assertion',
  { id: text().notNull().$defaultFn(cuid), expiresAt: at().notNull() },
  (t): PgTableExtraConfigValue[] => [primaryKey({ name: 'oauth_client_assertion_pkey', columns: [t.id] })],
);
