/**
 * The "?" button's help bubbles (`CExplanationPopup`): a chain of popups in the screen's own file, each with a
 * tail pointing at what it explains, a page number, arrows to the next and the previous one, and a cross. A
 * popup whose file says `res_file_controls` takes its contents from ExplanationPopup.res and is as tall as its
 * text. TF2 grows each out of its tail in half a second; here it is simply open. Pure.
 */

import { clamp } from '@/lib/core/math';
import { parseDim, resolveAxis, screenScale, type Rect } from '@/lib/tf2-hud/layout/geometry';
import type { PanelNode, Scene } from '@/lib/tf2-hud/scene/types';
import { pickFont } from '@/lib/tf2-hud/scheme/scheme';
import { blockProps } from '../custom-hud/block-props';
import type { SceneSource } from '../custom-hud/scene';
import { at, text, type Common, type Fill } from './fill';
import type { FlowTarget } from './flow-scene';

/** The contents of the popups that have none of their own, and the popups over the dashboard's side panels. */
export const EXPLANATION_FILE = 'resource/ui/explanationpopup.res';
export const GLOBAL_EXPLANATIONS_FILE = 'resource/ui/globalexplanations.res';
export const EXPLANATION_FILES: readonly string[] = [EXPLANATION_FILE, GLOBAL_EXPLANATIONS_FILE];

const TAIL = 'materials/vgui/callout_tail';

const popup = (source: SceneSource, file: string, name: string) => blockProps(source.readText(file) ?? '', source, name);

/** The popups a "?" steps through, following `next_explanation` from the first. */
export function explanationChain(source: SceneSource, file: string, first: string): string[] {
  const out: string[] = [];
  for (let name = first; name && !out.includes(name); ) {
    const props = popup(source, file, name);
    if (!props) break;
    out.push(name);
    name = props.get('next_explanation') ?? '';
  }
  return out;
}

/** Opens the chain's popup number `index`. Its name, or null when the file has none. */
export function fillExplanation(input: Common, fill: Fill, file: string, first: string, index: number): string | null {
  const { source, screen } = input;
  const chain = explanationChain(source, file, first);
  const name = chain[index];
  const props = name && popup(source, file, name);
  if (!name || !props) return null;
  const wide = props.num('end_wide', 250);
  let tall = props.num('end_tall', 140);
  if (props.num('res_file_controls', 0)) {
    const words = (key: string) => {
      const raw = props.get(key) ?? '';
      return raw.startsWith('#') ? text(source, raw.slice(1), '') : raw;
    };
    const body = words('explanation_body');
    fill.vars.set('title', words('explanation_title'));
    fill.vars.set('body', body);
    const label = blockProps(source.readText(EXPLANATION_FILE) ?? '', source, 'TextLabel');
    const px = (pickFont(source.scheme, label?.get('font') ?? 'HudFontSmall', screen.h)?.px ?? 24) / screenScale(screen);
    // No text is measured here: a letter is about half as wide as it is tall.
    const perLine = Math.max(8, Math.floor((wide - 20) / (px * 0.5)));
    const lines = body.split('\n').reduce((n, line) => n + Math.max(1, Math.ceil(line.length / perLine)), 0);
    tall = (label?.num('ypos', 45) ?? 45) + lines * px * 1.1 + 30;
    fill.embeds.set(at(file, name), [
      {
        file: EXPLANATION_FILE,
        // `OnSizeChanged` keeps these in the popup's corners.
        panels: {
          prevbutton: { visible: index > 0 ? '1' : '0', xpos: '0', ypos: 'rs1' },
          nextbutton: { visible: index < chain.length - 1 ? '1' : '0', xpos: 'rs1', ypos: 'rs1' },
          positionlabel: { visible: chain.length > 1 ? '1' : '0', ypos: 'rs1' },
          closebutton: { xpos: 'rs1', ypos: '0' },
        },
      },
    ]);
  }
  fill.vars.set('explanationnumber', `${index + 1}/${chain.length}`);
  fill.set.set(at(file, name), {
    controlname: 'EditablePanel',
    visible: '1',
    xpos: props.get('end_x') ?? '0',
    ypos: props.get('end_y') ?? '0',
    wide: String(wide),
    tall: String(tall),
  });
  return name;
}

/** Its tail (`CExplanationPopup::PositionCallout`), behind it. */
export function withTail(input: Common, scene: Scene, file: string, name: string): Scene {
  const { source, screen } = input;
  const i = scene.nodes.findIndex((n) => n.file === file && n.name.toLowerCase() === name.toLowerCase());
  const node = scene.nodes[i];
  const props = popup(source, file, name);
  if (!node || !props) return scene;
  const parent: Rect = scene.nodes.find((n) => n.id === node.parentId)?.rect ?? { x: 0, y: 0, ...screen };
  const scale = screenScale(screen);
  const box = node.rect;
  const tip = {
    x: parent.x + resolveAxis(parseDim(props.get('callout_inparents_x')), parent.w, scale),
    y: parent.y + resolveAxis(parseDim(props.get('callout_inparents_y')), parent.h, scale),
  };
  const xres = (n: number) => (n * screen.w) / 640;
  // The tail leaves a side where the tip is beyond it, else the top or the bottom.
  const across = tip.x >= box.x && tip.x <= box.x + box.w;
  const along = (pos: number, start: number, size: number) =>
    start + clamp(pos - start - xres(10), xres(15), Math.max(xres(15), size - xres(35)));
  const a = across
    ? { x: along(tip.x, box.x, box.w), y: tip.y > box.y ? box.y + box.h : box.y }
    : { x: tip.x > box.x ? box.x + box.w : box.x, y: along(tip.y, box.y, box.h) };
  const b = across ? { x: a.x + xres(20), y: a.y } : { x: a.x, y: a.y + xres(20) };
  const left = Math.min(tip.x, a.x, b.x);
  const top = Math.min(tip.y, a.y, b.y);
  const rect = { x: left, y: top, w: Math.max(tip.x, a.x, b.x) - left, h: Math.max(tip.y, a.y, b.y) - top };
  const tail: PanelNode = {
    ...node,
    id: `${node.id}/tail`,
    name: 'calloutarrow',
    rect,
    command: undefined,
    ops: [{ t: 'image', rect, path: TAIL, tail: [tip, b, a] }],
  };
  return {
    ...scene,
    nodes: [...scene.nodes.slice(0, i), tail, ...scene.nodes.slice(i)],
    images: scene.images.includes(TAIL) ? scene.images : [...scene.images, TAIL],
  };
}

/** Whether a button is one of the open popup's own: nothing else takes a press while it is up. */
export const inExplanation = (t: FlowTarget, scene: Scene, file: string, name: string): boolean => {
  const byId = new Map(scene.nodes.map((n) => [n.id, n]));
  for (let n = byId.get(t.id); n; n = n.parentId ? byId.get(n.parentId) : undefined)
    if (n.file === file && n.name.toLowerCase() === name.toLowerCase()) return true;
  return false;
};

/** What its buttons do to the open popup's number: undefined for another button, null to close. */
export function explanationStep(command: string, index: number): number | null | undefined {
  if (command === 'nextexplanation') return index + 1;
  if (command === 'prevexplanation') return Math.max(0, index - 1);
  if (command === 'close') return null;
  return undefined;
}
