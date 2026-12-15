/**
 * Which Steam account an admin's input names. A wrong parse tracks (and stores the match history of) the wrong person,
 * so every input form the add-member box accepts is pinned here.
 */
import { describe, expect, it } from 'vitest';
import { accountIdToSteam64, parseSteamInput, steam64ToAccountId } from '../ids';

describe('steam ids', () => {
  it('converts between SteamID64 and the 32-bit account id', () => {
    expect(steam64ToAccountId('76561198359555614')).toBe(399289886);
    expect(accountIdToSteam64(399289886)).toBe('76561198359555614');
  });

  it('refuses a SteamID64 outside the individual-account range', () => {
    expect(steam64ToAccountId('76561197960265728')).toBeNull();
    expect(steam64ToAccountId('12345678901234567')).toBeNull();
  });
});

describe('parseSteamInput', () => {
  it.each([
    ['399289886', 399289886],
    ['76561198359555614', 399289886],
    ['[U:1:399289886]', 399289886],
    ['https://steamcommunity.com/profiles/76561198359555614/', 399289886],
    ['steamcommunity.com/profiles/76561198359555614', 399289886],
    ['https://rmhstudios.com/deadlock/player/399289886', 399289886],
  ])('reads %s as account %i', (input, accountId) => {
    expect(parseSteamInput(input)).toEqual({ kind: 'account', accountId });
  });

  it('reads a vanity profile link as a vanity name to resolve', () => {
    expect(parseSteamInput('https://steamcommunity.com/id/some_name/')).toEqual({
      kind: 'vanity',
      vanity: 'some_name',
    });
  });

  it('treats anything else as a name search, and empty input as empty', () => {
    expect(parseSteamInput('  ')).toEqual({ kind: 'empty' });
    expect(parseSteamInput('C9 avg')).toEqual({ kind: 'name', query: 'C9 avg' });
    expect(parseSteamInput('0')).toEqual({ kind: 'name', query: '0' });
  });
});
