/** The line that marks a bot user as a minted RMexcHange trader persona (in `User.botPersona`). Pure. */
export const TRADING_LINE = 'TRADING: ';

export function isTraderPersona(persona: string): boolean {
  return persona.split('\n').some((l) => l.startsWith(TRADING_LINE));
}
