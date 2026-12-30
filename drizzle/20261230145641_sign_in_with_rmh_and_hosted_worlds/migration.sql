CREATE TABLE "hosted_world" (
	"id" text PRIMARY KEY,
	"game" varchar(40) NOT NULL,
	"ownerId" text NOT NULL,
	"name" varchar(40) NOT NULL,
	"listed" boolean DEFAULT false NOT NULL,
	"code" varchar(8) NOT NULL,
	"passwordHash" text,
	"passwordVersion" integer DEFAULT 0 NOT NULL,
	"maxPlayers" integer NOT NULL,
	"epoch" integer DEFAULT 0 NOT NULL,
	"hostId" text,
	"hostKey" text,
	"beatAt" timestamp(3),
	"leaseUntil" timestamp(3),
	"passTo" text,
	"passUntil" timestamp(3),
	"playerIds" text[] DEFAULT '{}'::text[] NOT NULL,
	"direct" text[] DEFAULT '{}'::text[] NOT NULL,
	"version" varchar(32),
	"build" varchar(64),
	"format" integer,
	"playedSeconds" integer DEFAULT 0 NOT NULL,
	"lastPlayedAt" timestamp(3),
	"createdAt" timestamp(3) DEFAULT CURRENT_TIMESTAMP NOT NULL,
	"updatedAt" timestamp(3) NOT NULL
);

CREATE TABLE "hosted_world_member" (
	"worldId" text,
	"userId" text,
	"passwordVersion" integer DEFAULT 0 NOT NULL,
	"banned" boolean DEFAULT false NOT NULL,
	"joinedAt" timestamp(3) DEFAULT CURRENT_TIMESTAMP NOT NULL,
	"lastSeenAt" timestamp(3) DEFAULT CURRENT_TIMESTAMP NOT NULL,
	CONSTRAINT "hosted_world_member_pkey" PRIMARY KEY("worldId","userId")
);

CREATE TABLE "hosted_world_save" (
	"id" text PRIMARY KEY,
	"worldId" text NOT NULL,
	"epoch" integer NOT NULL,
	"byId" text,
	"storageKey" text NOT NULL,
	"size" integer NOT NULL,
	"version" varchar(32),
	"format" integer,
	"playedSeconds" integer DEFAULT 0 NOT NULL,
	"createdAt" timestamp(3) DEFAULT CURRENT_TIMESTAMP NOT NULL
);

CREATE TABLE "jwks" (
	"id" text PRIMARY KEY,
	"publicKey" text NOT NULL,
	"privateKey" text NOT NULL,
	"createdAt" timestamp(3) DEFAULT CURRENT_TIMESTAMP NOT NULL,
	"expiresAt" timestamp(3),
	"alg" text,
	"crv" text
);

CREATE TABLE "oauth_access_token" (
	"id" text PRIMARY KEY,
	"token" text NOT NULL,
	"clientId" text NOT NULL,
	"sessionId" text,
	"userId" text,
	"referenceId" text,
	"authorizationCodeId" text,
	"resources" text[],
	"requestedUserInfoClaims" text[],
	"refreshId" text,
	"expiresAt" timestamp(3) NOT NULL,
	"createdAt" timestamp(3) NOT NULL,
	"revoked" timestamp(3),
	"confirmation" jsonb,
	"scopes" text[] NOT NULL
);

CREATE TABLE "oauth_client" (
	"id" text PRIMARY KEY,
	"clientId" text NOT NULL,
	"clientSecret" text,
	"clientDiscoveryId" text,
	"disabled" boolean DEFAULT false,
	"skipConsent" boolean,
	"enableEndSession" boolean,
	"subjectType" text,
	"scopes" text[],
	"clientCredentialsScopes" text[],
	"userId" text,
	"createdAt" timestamp(3),
	"updatedAt" timestamp(3),
	"name" text,
	"uri" text,
	"icon" text,
	"contacts" text[],
	"tos" text,
	"policy" text,
	"softwareId" text,
	"softwareVersion" text,
	"softwareStatement" text,
	"redirectUris" text[] NOT NULL,
	"postLogoutRedirectUris" text[],
	"backchannelLogoutUri" text,
	"backchannelLogoutSessionRequired" boolean,
	"tokenEndpointAuthMethod" text,
	"applicationType" text,
	"jwks" text,
	"jwksUri" text,
	"grantTypes" text[],
	"responseTypes" text[],
	"requirePKCE" boolean,
	"dpopBoundAccessTokens" boolean DEFAULT false,
	"referenceId" text,
	"metadata" jsonb
);

CREATE TABLE "oauth_client_assertion" (
	"id" text PRIMARY KEY,
	"expiresAt" timestamp(3) NOT NULL
);

CREATE TABLE "oauth_client_resource" (
	"id" text PRIMARY KEY,
	"clientId" text NOT NULL,
	"resourceId" text NOT NULL,
	"metadata" jsonb,
	"createdAt" timestamp(3)
);

CREATE TABLE "oauth_consent" (
	"id" text PRIMARY KEY,
	"clientId" text NOT NULL,
	"userId" text,
	"referenceId" text,
	"resources" text[],
	"requestedUserInfoClaims" text[],
	"scopes" text[] NOT NULL,
	"createdAt" timestamp(3) NOT NULL,
	"updatedAt" timestamp(3) NOT NULL
);

CREATE TABLE "oauth_refresh_token" (
	"id" text PRIMARY KEY,
	"token" text NOT NULL,
	"clientId" text NOT NULL,
	"sessionId" text,
	"userId" text NOT NULL,
	"referenceId" text,
	"authorizationCodeId" text,
	"resources" text[],
	"requestedUserInfoClaims" text[],
	"expiresAt" timestamp(3) NOT NULL,
	"createdAt" timestamp(3) NOT NULL,
	"revoked" timestamp(3),
	"rotatedAt" timestamp(3),
	"rotationReplayResponse" text,
	"rotationReplayExpiresAt" timestamp(3),
	"authTime" timestamp(3),
	"confirmation" jsonb,
	"scopes" text[] NOT NULL
);

CREATE TABLE "oauth_resource" (
	"id" text PRIMARY KEY,
	"identifier" text NOT NULL,
	"name" text NOT NULL,
	"accessTokenTtl" integer,
	"refreshTokenTtl" integer,
	"signingAlgorithm" text,
	"signingKeyId" text,
	"allowedScopes" text[],
	"customClaims" jsonb,
	"dpopBoundAccessTokensRequired" boolean DEFAULT false,
	"disabled" boolean DEFAULT false,
	"createdAt" timestamp(3),
	"updatedAt" timestamp(3),
	"policyVersion" integer DEFAULT 1,
	"metadata" jsonb
);

CREATE UNIQUE INDEX "hosted_world_code_key" ON "hosted_world" ("code");
CREATE INDEX "hosted_world_ownerId_idx" ON "hosted_world" ("ownerId");
CREATE INDEX "hosted_world_game_listed_lastPlayedAt_idx" ON "hosted_world" ("game","listed","lastPlayedAt");
CREATE INDEX "hosted_world_member_userId_lastSeenAt_idx" ON "hosted_world_member" ("userId","lastSeenAt");
CREATE INDEX "hosted_world_save_worldId_createdAt_idx" ON "hosted_world_save" ("worldId","createdAt");
CREATE INDEX "hosted_world_save_byId_idx" ON "hosted_world_save" ("byId");
CREATE UNIQUE INDEX "oauth_access_token_token_key" ON "oauth_access_token" ("token");
CREATE INDEX "oauth_access_token_clientId_idx" ON "oauth_access_token" ("clientId");
CREATE INDEX "oauth_access_token_sessionId_idx" ON "oauth_access_token" ("sessionId");
CREATE INDEX "oauth_access_token_userId_idx" ON "oauth_access_token" ("userId");
CREATE INDEX "oauth_access_token_authorizationCodeId_idx" ON "oauth_access_token" ("authorizationCodeId");
CREATE INDEX "oauth_access_token_refreshId_idx" ON "oauth_access_token" ("refreshId");
CREATE UNIQUE INDEX "oauth_client_clientId_key" ON "oauth_client" ("clientId");
CREATE INDEX "oauth_client_userId_idx" ON "oauth_client" ("userId");
CREATE UNIQUE INDEX "oauth_client_resource_clientId_resourceId_key" ON "oauth_client_resource" ("clientId","resourceId");
CREATE INDEX "oauth_client_resource_resourceId_idx" ON "oauth_client_resource" ("resourceId");
CREATE INDEX "oauth_consent_clientId_idx" ON "oauth_consent" ("clientId");
CREATE INDEX "oauth_consent_userId_idx" ON "oauth_consent" ("userId");
CREATE UNIQUE INDEX "oauth_refresh_token_token_key" ON "oauth_refresh_token" ("token");
CREATE INDEX "oauth_refresh_token_clientId_idx" ON "oauth_refresh_token" ("clientId");
CREATE INDEX "oauth_refresh_token_sessionId_idx" ON "oauth_refresh_token" ("sessionId");
CREATE INDEX "oauth_refresh_token_userId_idx" ON "oauth_refresh_token" ("userId");
CREATE INDEX "oauth_refresh_token_authorizationCodeId_idx" ON "oauth_refresh_token" ("authorizationCodeId");
CREATE UNIQUE INDEX "oauth_resource_identifier_key" ON "oauth_resource" ("identifier");
ALTER TABLE "hosted_world" ADD CONSTRAINT "hosted_world_ownerId_fkey" FOREIGN KEY ("ownerId") REFERENCES "user"("id") ON DELETE CASCADE ON UPDATE CASCADE;
ALTER TABLE "hosted_world_member" ADD CONSTRAINT "hosted_world_member_worldId_fkey" FOREIGN KEY ("worldId") REFERENCES "hosted_world"("id") ON DELETE CASCADE ON UPDATE CASCADE;
ALTER TABLE "hosted_world_member" ADD CONSTRAINT "hosted_world_member_userId_fkey" FOREIGN KEY ("userId") REFERENCES "user"("id") ON DELETE CASCADE ON UPDATE CASCADE;
ALTER TABLE "hosted_world_save" ADD CONSTRAINT "hosted_world_save_worldId_fkey" FOREIGN KEY ("worldId") REFERENCES "hosted_world"("id") ON DELETE CASCADE ON UPDATE CASCADE;
ALTER TABLE "hosted_world_save" ADD CONSTRAINT "hosted_world_save_byId_fkey" FOREIGN KEY ("byId") REFERENCES "user"("id") ON DELETE SET NULL ON UPDATE CASCADE;
ALTER TABLE "oauth_access_token" ADD CONSTRAINT "oauth_access_token_clientId_fkey" FOREIGN KEY ("clientId") REFERENCES "oauth_client"("clientId") ON DELETE CASCADE ON UPDATE CASCADE;
ALTER TABLE "oauth_access_token" ADD CONSTRAINT "oauth_access_token_sessionId_fkey" FOREIGN KEY ("sessionId") REFERENCES "session"("id") ON DELETE SET NULL ON UPDATE CASCADE;
ALTER TABLE "oauth_access_token" ADD CONSTRAINT "oauth_access_token_userId_fkey" FOREIGN KEY ("userId") REFERENCES "user"("id") ON DELETE CASCADE ON UPDATE CASCADE;
ALTER TABLE "oauth_access_token" ADD CONSTRAINT "oauth_access_token_refreshId_fkey" FOREIGN KEY ("refreshId") REFERENCES "oauth_refresh_token"("id") ON DELETE CASCADE ON UPDATE CASCADE;
ALTER TABLE "oauth_client" ADD CONSTRAINT "oauth_client_userId_fkey" FOREIGN KEY ("userId") REFERENCES "user"("id") ON DELETE CASCADE ON UPDATE CASCADE;
ALTER TABLE "oauth_client_resource" ADD CONSTRAINT "oauth_client_resource_clientId_fkey" FOREIGN KEY ("clientId") REFERENCES "oauth_client"("clientId") ON DELETE CASCADE ON UPDATE CASCADE;
ALTER TABLE "oauth_client_resource" ADD CONSTRAINT "oauth_client_resource_resourceId_fkey" FOREIGN KEY ("resourceId") REFERENCES "oauth_resource"("identifier") ON DELETE CASCADE ON UPDATE CASCADE;
ALTER TABLE "oauth_consent" ADD CONSTRAINT "oauth_consent_clientId_fkey" FOREIGN KEY ("clientId") REFERENCES "oauth_client"("clientId") ON DELETE CASCADE ON UPDATE CASCADE;
ALTER TABLE "oauth_consent" ADD CONSTRAINT "oauth_consent_userId_fkey" FOREIGN KEY ("userId") REFERENCES "user"("id") ON DELETE CASCADE ON UPDATE CASCADE;
ALTER TABLE "oauth_refresh_token" ADD CONSTRAINT "oauth_refresh_token_clientId_fkey" FOREIGN KEY ("clientId") REFERENCES "oauth_client"("clientId") ON DELETE CASCADE ON UPDATE CASCADE;
ALTER TABLE "oauth_refresh_token" ADD CONSTRAINT "oauth_refresh_token_sessionId_fkey" FOREIGN KEY ("sessionId") REFERENCES "session"("id") ON DELETE SET NULL ON UPDATE CASCADE;
ALTER TABLE "oauth_refresh_token" ADD CONSTRAINT "oauth_refresh_token_userId_fkey" FOREIGN KEY ("userId") REFERENCES "user"("id") ON DELETE CASCADE ON UPDATE CASCADE;
