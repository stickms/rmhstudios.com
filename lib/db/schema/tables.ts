/**
 * Every table and enum of the database, one file per domain. A change here needs a migration: `pnpm db:migration <name>`
 * writes it from the difference, and `pnpm db:verify` proves the two agree.
 */
export * from './auth';
export * from './builds';
export * from './competitive';
export * from './deadlock';
export * from './deletion';
export * from './developer';
export * from './discord';
export * from './doctrine';
export * from './economy';
export * from './email';
export * from './events';
export * from './exchange';
export * from './fanout';
export * from './games';
export * from './games-altair';
export * from './games-rmhbox';
export * from './games-slice-it';
export * from './games-synapse-storm';
export * from './games-tf2';
export * from './games-versecraft';
export * from './hearth';
export * from './library';
export * from './medschools';
export * from './messaging';
export * from './moderation';
export * from './oauth';
export * from './profile';
export * from './research';
export * from './rideshare';
export * from './rmhcharacters';
export * from './rmhladder';
export * from './rmhmusic';
export * from './rmhstudy';
export * from './rmhtube';
export * from './rmhtype';
export * from './rmhvibe';
export * from './social';
export * from './studio';
export * from './sync';
export * from './toolbox';
export * from './worlds';
export * from './cloud-saves';
export * from './harbours';
