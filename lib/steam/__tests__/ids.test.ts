/**
 * Which Steam account a pasted id names. A wrong parse tracks (and stores the match history of) the wrong person, or
 * shows someone else's profile, so every form `parseSteamId` accepts is pinned here.
 */
import { describe, expect, it } from 'vitest';
import {
  accountIdToInviteCode,
  accountIdToSteam2,
  accountIdToSteam3,
  accountIdToSteam64,
  inviteCodeToAccountId,
  parseSteamId,
  profileUrlFor,
  steam64ToAccountId,
} from '../ids';

const ID = 399289886;
const ID64 = '76561198359555614';

describe('steam id conversions', () => {
  it('converts between SteamID64 and the 32-bit account id', () => {
    expect(steam64ToAccountId(ID64)).toBe(ID);
    expect(accountIdToSteam64(ID)).toBe(ID64);
  });

  it('refuses a SteamID64 outside the individual-account range', () => {
    expect(steam64ToAccountId('76561197960265728')).toBeNull();
    expect(steam64ToAccountId('12345678901234567')).toBeNull();
  });

  it('writes the other spellings', () => {
    expect(accountIdToSteam3(ID)).toBe('[U:1:399289886]');
    // N = 2Z + Y: 399289886 = 2 * 199644943 + 0
    expect(accountIdToSteam2(ID)).toBe('STEAM_1:0:199644943');
    expect(accountIdToSteam2(ID + 1)).toBe('STEAM_1:1:199644943');
    expect(profileUrlFor(ID)).toBe(`https://steamcommunity.com/profiles/${ID64}`);
  });

  it('round-trips quick-invite codes (hex written with bcdfghjkmnpqrtvw)', () => {
    // 399289886 = 0x17ccae1e
    expect(accountIdToInviteCode(ID)).toBe('ckrr-pvcv');
    expect(inviteCodeToAccountId('ckrr-pvcv')).toBe(ID);
    expect(inviteCodeToAccountId('CKRRPVCV')).toBe(ID);
    for (const n of [1, 15, 16, 65535, 4294967295]) expect(inviteCodeToAccountId(accountIdToInviteCode(n))).toBe(n);
    expect(inviteCodeToAccountId('abc')).toBeNull();
  });
});

describe('parseSteamId', () => {
  it.each([
    ['399289886', 'account'],
    [ID64, 'steam64'],
    ['[U:1:399289886]', 'steam3'],
    ['U:1:399289886', 'steam3'],
    ['STEAM_1:0:199644943', 'steam2'],
    ['STEAM_0:0:199644943', 'steam2'],
    [`https://steamcommunity.com/profiles/${ID64}/`, 'profile-link'],
    [`steamcommunity.com/profiles/${ID64}`, 'profile-link'],
    [`https://steamcommunity.com/profiles/${ID64}/games/?tab=all`, 'profile-link'],
    [`steam://url/SteamIDPage/${ID64}`, 'profile-link'],
    ['https://steamcommunity.com/miniprofile/399289886', 'profile-link'],
    ['https://s.team/p/ckrr-pvcv', 'invite-link'],
    ['https://rmhstudios.com/deadlock/player/399289886', 'account'],
  ])('reads %s as the account (%s)', (input, via) => {
    expect(parseSteamId(input)).toEqual({ kind: 'account', accountId: ID, via });
  });

  it('reads STEAM_X:1:Z as the odd account', () => {
    expect(parseSteamId('STEAM_1:1:199644943')).toEqual({ kind: 'account', accountId: ID + 1, via: 'steam2' });
  });

  it('reads a custom profile link as a name for Steam to resolve', () => {
    expect(parseSteamId('https://steamcommunity.com/id/some_name/')).toEqual({ kind: 'vanity', vanity: 'some_name' });
    expect(parseSteamId('steamcommunity.com/id/gabelogannewell')).toEqual({
      kind: 'vanity',
      vanity: 'gabelogannewell',
    });
  });

  it('marks a single word as a possible custom name, and leaves other text a name search', () => {
    expect(parseSteamId('keenan_99')).toEqual({ kind: 'name', query: 'keenan_99', vanity: 'keenan_99' });
    expect(parseSteamId('C9 avg')).toEqual({ kind: 'name', query: 'C9 avg', vanity: null });
    expect(parseSteamId('0')).toEqual({ kind: 'name', query: '0', vanity: null });
    expect(parseSteamId('  ')).toEqual({ kind: 'empty' });
  });

  it('never reads an out-of-range id as an account', () => {
    expect(parseSteamId('[U:1:0]').kind).toBe('name');
    expect(parseSteamId('4294967296').kind).toBe('name');
    expect(parseSteamId('12345678901234567').kind).toBe('name');
  });
});
