/** The files of TF2's loading screen (loading-screen.ts), apart from it so a list of files loads no scene code. */

const ui = (name: string) => `resource/ui/${name}.res`;

export const STATS_FILE = ui('statsummary');
export const STATS_EMBEDDED_FILE = ui('statsummary_embedded');
export const ROW_FILE = ui('leaderboardentry');
export const DIALOG_FILE = 'resource/loadingdialognobanner.res';
export const DIALOG_SCHEME_FILE = 'resource/sourcescheme.res';
/** What Valve's SourceScheme is based on. */
export const DIALOG_SCHEME_BASE = 'resource/sourceschemebase.res';

export const LOADING_FILES: readonly string[] = [STATS_FILE, STATS_EMBEDDED_FILE, ROW_FILE, DIALOG_FILE, DIALOG_SCHEME_FILE, DIALOG_SCHEME_BASE];
