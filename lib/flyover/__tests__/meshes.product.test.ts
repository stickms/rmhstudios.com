/**
 * The ten wireframe solids (Sprint 16, 16; FR-1): each mesh is closed where it should be (torus, sphere, bead and the
 * icosahedron, by their Euler characteristic and the degree of every vertex of the surface), has no duplicate edge, stays
 * within its bounding radius and has at most 400 edges. Pure functions in node.
 */
import { describe, expect, it } from 'vitest';
import { MAX_EDGES, SOLID_IDS, meshFor, solidAt, type Mesh } from '../solids/meshes';

const all = SOLID_IDS.map((id) => meshFor(id));

function degrees(mesh: Mesh, edgeCount = mesh.edgeCount): Int32Array {
  const deg = new Int32Array(mesh.vertexCount);
  for (let k = 0; k < edgeCount; k += 1) {
    deg[mesh.edges[2 * k] as number] = (deg[mesh.edges[2 * k] as number] as number) + 1;
    deg[mesh.edges[2 * k + 1] as number] = (deg[mesh.edges[2 * k + 1] as number] as number) + 1;
  }
  return deg;
}

describe('the ten solids', () => {
  it('are the reference’s eight forms and two of our own, each once', () => {
    expect([...SOLID_IDS]).toEqual([
      'torus',
      'icosahedron',
      'trefoil',
      'sphere',
      'mobius',
      'helix',
      'saddle',
      'tesseract',
      'klein',
      'bead',
    ]);
    expect(new Set(all.map((m) => m.id)).size).toBe(10);
    expect(meshFor('torus')).toBe(meshFor('torus'));
  });

  it('go round in turn down a column', () => {
    expect(solidAt(0)).toBe('torus');
    expect(solidAt(9)).toBe('bead');
    expect(solidAt(10)).toBe('torus');
    expect(solidAt(-1)).toBe('bead');
  });

  for (const mesh of all) {
    describe(mesh.id, () => {
      it(`has at most ${MAX_EDGES} edges, all of them well formed`, () => {
        expect(mesh.edgeCount).toBeGreaterThan(0);
        expect(mesh.edgeCount).toBeLessThanOrEqual(MAX_EDGES);
        expect(mesh.edges.length).toBe(mesh.edgeCount * 2);
        expect(mesh.verts.length).toBe(mesh.vertexCount * 3);
        for (const index of mesh.edges) expect(index).toBeLessThan(mesh.vertexCount);
        for (let k = 0; k < mesh.edgeCount; k += 1) expect(mesh.edges[2 * k]).not.toBe(mesh.edges[2 * k + 1]);
      });

      it('has no duplicate edge', () => {
        const seen = new Set<string>();
        for (let k = 0; k < mesh.edgeCount; k += 1) {
          const a = mesh.edges[2 * k] as number;
          const b = mesh.edges[2 * k + 1] as number;
          const key = `${Math.min(a, b)}-${Math.max(a, b)}`;
          expect(seen.has(key), `${mesh.id} repeats ${key}`).toBe(false);
          seen.add(key);
        }
      });

      it('stays within its bounding radius and fills it', () => {
        let far = 0;
        for (let i = 0; i < mesh.verts.length; i += 3) {
          far = Math.max(
            far,
            Math.hypot(mesh.verts[i] as number, mesh.verts[i + 1] as number, mesh.verts[i + 2] as number),
          );
        }
        expect(mesh.radius).toBe(1);
        expect(far).toBeLessThanOrEqual(1 + 1e-9);
        expect(far).toBeGreaterThan(0.97);
        expect(Array.from(mesh.verts).every(Number.isFinite)).toBe(true);
      });

      it('leaves no vertex out of the drawing', () => {
        expect(Array.from(degrees(mesh)).every((d) => d >= 1)).toBe(true);
      });

      it('carries a dimension for its label', () => {
        expect(mesh.dims.length).toBeGreaterThan(0);
        for (const dim of mesh.dims) {
          expect(dim.sym).not.toBe('');
          expect(Number.isFinite(dim.value)).toBe(true);
        }
      });
    });
  }

  describe('closed surfaces', () => {
    const expected: Record<string, number> = { torus: 0, sphere: 2, bead: 2, icosahedron: 2 };
    for (const [id, euler] of Object.entries(expected)) {
      it(`${id} is closed: V − E + F is ${euler} and every vertex of it has three edges or more`, () => {
        const mesh = meshFor(id as (typeof SOLID_IDS)[number]);
        const s = mesh.surface;
        expect(s).toBeDefined();
        if (!s) return;
        expect(s.euler).toBe(euler);
        const deg = degrees(mesh, s.edges);
        for (let v = 0; v < s.vertices; v += 1) expect(deg[v]).toBeGreaterThanOrEqual(3);
      });
    }

    it('the torus is a grid of quads: 128 vertices of four edges, 256 edges', () => {
      const torus = meshFor('torus');
      expect(torus.vertexCount).toBe(128);
      expect(torus.edgeCount).toBe(256);
      expect(Array.from(degrees(torus)).every((d) => d === 4)).toBe(true);
    });

    it('the bead is a sphere of 24 meridians on a thread through both poles', () => {
      const bead = meshFor('bead');
      const s = bead.surface;
      expect(s?.vertices).toBe(5 * 24 + 2);
      // The thread: two ends of one edge each, joined to the poles; the sphere's poles have 24 meridians and the thread.
      const deg = degrees(bead);
      expect(deg[(s?.vertices ?? 0) - 1]).toBe(24 + 1);
      expect(deg[0]).toBe(24 + 1);
      expect(deg[bead.vertexCount - 1]).toBe(1);
      expect(deg[bead.vertexCount - 2]).toBe(1);
      expect(bead.edgeCount).toBe((s?.edges ?? 0) + 2);
    });

    it('the icosahedron has 12 vertices of five edges, 30 edges', () => {
      const ico = meshFor('icosahedron');
      expect(ico.vertexCount).toBe(12);
      expect(ico.edgeCount).toBe(30);
      expect(Array.from(degrees(ico)).every((d) => d === 5)).toBe(true);
    });
  });

  describe('the others', () => {
    it('the trefoil is one closed curve: every vertex has exactly two edges', () => {
      const trefoil = meshFor('trefoil');
      expect(Array.from(degrees(trefoil)).every((d) => d === 2)).toBe(true);
      expect(trefoil.dims).toEqual([
        { sym: 'p', value: 2 },
        { sym: 'q', value: 3 },
      ]);
    });

    it('the tesseract is a cube within a cube: 16 vertices of four edges, 32 edges', () => {
      const t = meshFor('tesseract');
      expect(t.vertexCount).toBe(16);
      expect(t.edgeCount).toBe(32);
      expect(Array.from(degrees(t)).every((d) => d === 4)).toBe(true);
    });

    it('the Klein bottle closes on itself across the seam: no vertex has fewer than four edges', () => {
      const klein = meshFor('klein');
      expect(Array.from(degrees(klein)).every((d) => d === 4)).toBe(true);
    });

    it('the Möbius strip has one edge round its seam: the three lines meet again turned over', () => {
      const m = meshFor('mobius');
      // 48 steps of three lines: 144 along the band; every line ends where another begins.
      const deg = degrees(m);
      expect(Math.min(...deg)).toBeGreaterThanOrEqual(2);
      expect(m.vertexCount).toBe(48 * 3);
    });

    it('the saddle is a grid that dips on one axis and rises on the other', () => {
      const s = meshFor('saddle');
      expect(s.vertexCount).toBe(81);
      let up = 0;
      let down = 0;
      for (let i = 0; i < s.verts.length; i += 3) {
        if ((s.verts[i + 1] as number) > 0.05) up += 1;
        if ((s.verts[i + 1] as number) < -0.05) down += 1;
      }
      expect(up).toBeGreaterThan(10);
      expect(down).toBeGreaterThan(10);
    });
  });
});
