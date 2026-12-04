import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync, mkdtempSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';

// deploy/ensure-demucs-model.sh keeps the 180 MB model on the VPS. Run the real function against file:// URLs.
const script = resolve(import.meta.dirname, '../ensure-demucs-model.sh');
const dirs: string[] = [];
afterEach(() => {
  for (const dir of dirs.splice(0)) rmSync(dir, { recursive: true, force: true });
});

const payload = Buffer.from('fake onnx bytes');
const sha = createHash('sha256').update(payload).digest('hex');

function run(options: { source?: Buffer | null; sha?: string; bytes?: number; pre?: (modelDir: string) => void } = {}) {
  const root = mkdtempSync(join(tmpdir(), 'demucs-model-'));
  dirs.push(root);
  const modelDir = join(root, 'models', 'demucs');
  const source = join(root, 'source.onnx');
  const body = options.source === undefined ? payload : options.source;
  if (body) writeFileSync(source, body);
  if (options.pre) {
    spawnSync('mkdir', ['-p', modelDir]);
    options.pre(modelDir);
  }
  const result = spawnSync(
    'bash',
    [
      '-c',
      `set -uo pipefail
log() { printf '%s\\n' "$1"; }
. "${script}"
ensure_demucs_model
echo "rc=$?"
demucs_model_file`,
    ],
    {
      encoding: 'utf8',
      env: {
        ...process.env,
        DEMUCS_MODEL_DIR: modelDir,
        DEMUCS_MODEL_URL: `file://${source}`,
        DEMUCS_MODEL_SHA256: options.sha ?? sha,
        DEMUCS_MODEL_BYTES: String(options.bytes ?? payload.length),
      },
    },
  );
  const files = existsSync(modelDir) ? readdirSync(modelDir).sort() : [];
  return { out: result.stdout, files, modelDir };
}

describe('ensure_demucs_model', () => {
  const name = `htdemucs.${sha.slice(0, 12)}.onnx`;

  it('downloads, verifies and installs the file under a checksum-named path', () => {
    const { out, files } = run();
    expect(out).toContain('rc=0');
    expect(out).toContain('Demucs model installed');
    expect(files).toEqual([name]);
    expect(out.trim().endsWith(name)).toBe(true);
  });

  it('skips the download when the right file is already there', () => {
    const { out, files } = run({ pre: (dir) => writeFileSync(join(dir, name), payload), source: null });
    expect(out).toContain('already installed');
    expect(files).toEqual([name]);
  });

  it('serves nothing when the checksum does not match, and still returns 0', () => {
    const { out, files } = run({ sha: 'a'.repeat(64) });
    expect(out).toContain('rc=0');
    expect(out).toContain('failed its size or sha256 check');
    expect(files).toEqual([]);
  });

  it('returns 0 when the download fails', () => {
    const { out, files } = run({ source: null });
    expect(out).toContain('rc=0');
    expect(out).toContain('download failed');
    expect(files).toEqual([]);
  });

  it('replaces a re-sized partial file and removes an older pin', () => {
    const old = 'htdemucs.000000000000.onnx';
    const { files } = run({ pre: (dir) => writeFileSync(join(dir, old), 'old') });
    expect(files).toEqual([name]);
  });
});
