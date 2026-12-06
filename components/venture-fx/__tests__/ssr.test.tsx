// @vitest-environment node
import { renderToString } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import {
  AgenticBuild,
  ClipReveal,
  Cylinder,
  Disintegrate,
  Flip3D,
  Flythrough,
  FlythroughSection,
  Genie,
  LiquidReveal,
  MomentumField,
  Tunnel,
} from '../index';

/**
 * Every effect's server HTML is its designed fallback: all content present and readable, no canvas, no live state,
 * nothing that only the script would remove.
 */
describe('venture-fx server render', () => {
  it('LiquidReveal: the base picture and the overlay, no canvas', () => {
    const html = renderToString(
      <LiquidReveal base="/a.jpg" reveal="/b.jpg" alt="A gilded hall" tint="#c8a24a">
        <h1>Patient capital</h1>
      </LiquidReveal>,
    );
    expect(html).toContain('src="/a.jpg"');
    expect(html).toContain('alt="A gilded hall"');
    expect(html).toContain('<h1>Patient capital</h1>');
    expect(html).not.toContain('/b.jpg');
    expect(html).not.toContain('<canvas');
    expect(html).not.toContain('vfx-is-live');
  });

  it('Flythrough: an ordinary page of sections, no toggle until hydration', () => {
    const html = renderToString(
      <Flythrough enterLabel="Fly through" exitLabel="Back" navLabel="Sections">
        <FlythroughSection label="Nave">
          <p>The data hall</p>
        </FlythroughSection>
        <FlythroughSection label="Crypt" id="crypt">
          <p>Cooling</p>
        </FlythroughSection>
      </Flythrough>,
    );
    expect(html).toContain('<p>The data hall</p>');
    expect(html).toContain('id="crypt"');
    expect(html).toContain('aria-label="Nave"');
    expect(html).not.toContain('Fly through');
    expect(html).not.toContain('vfx-fly-on');
    expect(html).not.toContain('inert');
  });

  it('MomentumField: the labelled list (or the given fallback), no canvas', () => {
    const bodies = [
      { shape: 'sphere' as const, color: '#c33', label: 'Ruby', href: '/ruby' },
      { shape: 'torus' as const, color: '#3c3', label: 'Jade' },
      { shape: 'box' as const, color: '#33c' },
    ];
    const html = renderToString(<MomentumField bodies={bodies} label="Jewels to throw" />);
    expect(html).toContain('aria-label="Jewels to throw"');
    expect(html).toContain('<a href="/ruby">Ruby</a>');
    expect(html).toContain('Jade');
    expect(html).not.toContain('vfx-sr-only');
    expect(html).not.toContain('<canvas');
    const withFallback = renderToString(
      <MomentumField bodies={bodies} label="Jewels" fallback={<img src="/still.png" alt="" />} />,
    );
    expect(withFallback).toContain('src="/still.png"');
    expect(withFallback).toContain('vfx-sr-only');
  });

  it('Disintegrate: every chapter as its still and its copy', () => {
    const html = renderToString(
      <Disintegrate
        chapters={[
          { id: 'a', image: '/1.jpg', alt: 'First', content: <h2>One</h2> },
          { id: 'b', image: '/2.jpg', alt: 'Second', content: <h2>Two</h2> },
        ]}
        copyClassName="panel"
      />,
    );
    expect(html).toContain('src="/1.jpg"');
    expect(html).toContain('alt="Second"');
    expect(html).toContain('<h2>One</h2>');
    expect(html).toContain('<h2>Two</h2>');
    expect(html).toContain('vfx-dis-copy panel');
    expect(html).not.toContain('vfx-is-live');
  });

  it('Genie: the content, flat, and an empty slice layer', () => {
    const html = renderToString(
      <Genie>
        <article id="card">A card</article>
      </Genie>,
    );
    expect(html).toContain('<article id="card">A card</article>');
    expect(html.match(/id="card"/g)).toHaveLength(1);
    expect(html).not.toContain('vfx-genie-slice"');
    expect(html).not.toContain('vfx-genie-hidden');
  });

  it('Flip3D: both faces in the HTML', () => {
    const html = renderToString(<Flip3D front={<p>Front copy</p>} back={<a href="/more">Back link</a>} trigger="scroll" />);
    expect(html).toContain('<p>Front copy</p>');
    expect(html).toContain('<a href="/more">Back link</a>');
    expect(html).toContain('data-trigger="scroll"');
    expect(html).not.toContain('vfx-flip-armed');
    expect(html).not.toContain('aria-hidden');
  });

  it('Tunnel: the closing copy as plain content', () => {
    const html = renderToString(
      <Tunnel colors={['#fff', '#c8a24a', '#f00']} background="#0b0b0b">
        <h2>Come in</h2>
        <a href="/contact">Write to us</a>
      </Tunnel>,
    );
    expect(html).toContain('<h2>Come in</h2>');
    expect(html).toContain('href="/contact"');
    expect(html).not.toContain('vfx-is-live');
    expect(html).not.toContain('opacity');
  });

  it('ClipReveal: children whole, with the closed shape only as a custom property', () => {
    const html = renderToString(
      <ClipReveal shape="circle">
        <img src="/x.jpg" alt="A harbour" />
      </ClipReveal>,
    );
    expect(html).toContain('alt="A harbour"');
    expect(html).toContain('--vfx-clip-from:circle(0% at 50% 50%)');
    expect(html).not.toMatch(/[;"]clip-path:/);
    expect(html).not.toContain('vfx-clip-open');
    const wipe = renderToString(<ClipReveal shape="wipe">x</ClipReveal>);
    expect(wipe).toContain('--vfx-clip-from-rtl');
  });

  it('Cylinder: a plain list, not yet a cylinder', () => {
    const html = renderToString(
      <Cylinder
        items={['a', 'b', 'c', 'd']}
        getKey={(s) => s}
        renderItem={(s) => <a href={`/x/${s}`}>{s}</a>}
        label="Campuses"
        listClassName="grid"
      />,
    );
    expect(html.match(/<li /g)).toHaveLength(4);
    expect(html).toContain('href="/x/d"');
    expect(html).toContain('aria-label="Campuses"');
    expect(html).toContain('vfx-cyl-ring grid');
    expect(html).not.toContain('vfx-is-cylinder');
  });

  it('AgenticBuild: the finished section; cursors present but inert decoration', () => {
    const html = renderToString(
      <AgenticBuild agents={[{ name: 'Ada', color: '#c33' }]}>
        <h2 data-fx-build="">Built</h2>
        <p data-fx-build="Ada">By agents</p>
      </AgenticBuild>,
    );
    expect(html).toContain('<h2 data-fx-build="">Built</h2>');
    expect(html).toContain('By agents');
    expect(html).toContain('class="vfx-build-cursors" aria-hidden="true"');
    expect(html).not.toContain('vfx-build-armed');
    expect(html).not.toMatch(/data-fx-build="[^"]*" style=/);
  });
});
