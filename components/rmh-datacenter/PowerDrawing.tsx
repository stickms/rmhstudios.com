/**
 * The one-line drawing behind /rmh-datacenter/power, one sheet per station.
 *
 * Every sheet is the same 1000 x 560 plate. The two paths run at the middle third (A at 225, B at 345) and cross every
 * sheet edge at those heights, so the four sheets join into one drawing. The top third carries the station's title (set
 * by the page in HTML), the bottom third its drawing note hung from a leader line on the symbol it describes, and the
 * corner a title block with the sheet number, scale and revision like a real E-sheet. Symbols are 56 units and up, so at
 * the plate's scale on a laptop they are 60px or more.
 *
 * A path state is a word first and a stroke second: `live` runs yellow, `batt` is the UPS holding the load (a
 * dash-and-dot stroke), `dead` is grey dots with the breaker drawn open. The page says each one in text as well.
 */
import type { ReactNode } from 'react';

export type Feed = 'live' | 'lost' | 'gen';
type Rail = 'live' | 'batt' | 'dead';

export const PLATE_W = 1000;
export const PLATE_H = 560;
export const PATH_A = 225;
export const PATH_B = 345;
const SYM = 56;

export interface DrawingLabels {
  dead: string;
  hold: string;
  gen: string;
  live: string;
  open: string;
  titleBlock: string;
  sheet: string;
  scale: string;
  scaleValue: string;
  rev: string;
  of: string;
  genStart: string;
  genReady: string;
  upsFull: string;
  cabinet: string;
  ats: string;
  busA: string;
  busB: string;
}

/** A segment of one path between two x positions, in a state. */
function Run({ y, x1, x2, state, id }: { y: number; x1: number; x2: number; state: Rail; id: string }) {
  return <path className="pw-line" data-state={state} data-id={id} d={`M${x1} ${y}H${x2}`} />;
}

/** A circuit breaker: a 56 unit square, crossed when closed, one diagonal blade when open. */
function Breaker({ x, y, open }: { x: number; y: number; open?: boolean }) {
  const h = SYM / 2;
  return (
    <g className="pw-sym" data-dead={open ? 'true' : undefined}>
      <rect x={x - h} y={y - h} width={SYM} height={SYM} />
      {open ? (
        <path d={`M${x - 16} ${y + 16}L${x + 16} ${y - 16}`} />
      ) : (
        <path d={`M${x - 16} ${y - 16}L${x + 16} ${y + 16}M${x - 16} ${y + 16}L${x + 16} ${y - 16}`} />
      )}
    </g>
  );
}

/** A two-winding transformer: two overlapping circles. */
function Transformer({ x, y, dead }: { x: number; y: number; dead?: boolean }) {
  return (
    <g className="pw-sym" data-dead={dead ? 'true' : undefined}>
      <circle cx={x - 20} cy={y} r="32" />
      <circle cx={x + 20} cy={y} r="32" />
    </g>
  );
}

function Tag({ y, text }: { y: number; text: string }) {
  return (
    <text className="pw-tag" x="26" y={y - 18}>
      {text}
    </text>
  );
}

function Volt({
  x,
  y,
  text,
  anchor = 'middle',
}: {
  x: number;
  y: number;
  text: string;
  anchor?: 'start' | 'middle' | 'end';
}) {
  return (
    <text className="pw-volt" x={x} y={y} textAnchor={anchor}>
      {text}
    </text>
  );
}

/** The drawing note's leader: a shelf under the note, then a line with a dot on the symbol it describes. */
function Leader({ tx, ty }: { tx: number; ty: number }) {
  return (
    <g className="pw-leader">
      <path d="M40 432H470" />
      <path d={`M470 432L${tx} ${ty}`} />
      <circle cx={tx} cy={ty} r="5" />
    </g>
  );
}

function TitleBlock({ x, i, l }: { x: number; i: number; l: DrawingLabels }) {
  const y = 452;
  return (
    <g className="pw-tb">
      <rect x={x} y={y} width="250" height="92" />
      <path d={`M${x} ${y + 34}H${x + 250}M${x} ${y + 63}H${x + 250}M${x + 150} ${y + 34}V${y + 92}`} />
      <text x={x + 10} y={y + 23} className="pw-tb-big">
        {l.titleBlock}
      </text>
      <text x={x + 10} y={y + 53} className="pw-tb-s">
        {l.sheet}
      </text>
      <text x={x + 10} y={y + 82} className="pw-tb-s">
        {l.scale} {l.scaleValue}
      </text>
      <text x={x + 160} y={y + 56} className="pw-tb-v">
        E-10{i + 1}
      </text>
      <text x={x + 160} y={y + 82} className="pw-tb-s">
        {l.rev} C · {i + 1}/4
      </text>
    </g>
  );
}

/** The cabinet end of the drawing as a rack elevation: 42U, mounting rails, equipment lit. */
function RackElevation({ x, y, label, live }: { x: number; y: number; label: string; live: string }) {
  const w = 170;
  const h = 468;
  // equipment heights in U, 42 in all; the gaps are blanking panels
  const kit: Array<[number, number]> = [
    [1, 2],
    [4, 2],
    [7, 1],
    [9, 4],
    [14, 2],
    [17, 2],
    [20, 1],
    [22, 2],
    [25, 4],
    [30, 2],
    [33, 2],
    [36, 2],
    [39, 3],
  ];
  const u = (h - 24) / 42;
  return (
    <g className="pw-sym pw-cab">
      <rect x={x} y={y} width={w} height={h} />
      <path d={`M${x + 16} ${y + 8}V${y + h - 8}M${x + w - 16} ${y + 8}V${y + h - 8}`} />
      {kit.map(([at, span]) => (
        <rect key={at} className="pw-u" x={x + 22} y={y + 12 + at * u} width={w - 44} height={span * u - 3} />
      ))}
      {kit.map(([at]) => (
        <circle key={`d${at}`} className="pw-led" cx={x + 32} cy={y + 12 + at * u + 6} r="2.4" />
      ))}
      <text className="pw-flag" x={x + w / 2} y={y + h + 24} textAnchor="middle">
        {label}
      </text>
      <text className="pw-flag pw-flag-b" x={x + w / 2} y={y + h + 44} textAnchor="middle">
        {live}
      </text>
    </g>
  );
}

function Cell({ x, y }: { x: number; y: number }) {
  return <path d={`M${x} ${y - 14}V${y + 14}M${x + 10} ${y - 8}V${y + 8}`} />;
}

export function Segment({ i, feed, l }: { i: number; feed: Feed; l: DrawingLabels }) {
  const lost = feed === 'lost';
  const onGen = feed === 'gen';
  const aOut = feed !== 'live'; // utility side of A is open and dead
  // A path, by x on the sheet, as the three states above describe
  const runsA: ReactNode[] = [];
  const A = PATH_A;
  const B = PATH_B;
  const far = 1400;
  if (i === 0) runsA.push(<Run key="a" id="a" y={A} x1={-far} x2={PLATE_W + far} state={aOut ? 'dead' : 'live'} />);
  if (i === 1) {
    runsA.push(<Run key="a1" id="a1" y={A} x1={-far} x2={350} state={aOut ? 'dead' : 'live'} />);
    runsA.push(
      <Run key="a2" id="a2" y={A} x1={650} x2={PLATE_W + far} state={onGen ? 'dead' : lost ? 'batt' : 'live'} />,
    );
  }
  if (i === 2) {
    runsA.push(<Run key="a1" id="a1" y={A} x1={-far} x2={705} state={onGen ? 'dead' : lost ? 'batt' : 'live'} />);
    runsA.push(
      <Run key="a2" id="a2" y={A} x1={815} x2={PLATE_W + far} state={onGen ? 'live' : lost ? 'batt' : 'live'} />,
    );
  }
  if (i === 3)
    runsA.push(<Run key="a" id="a" y={A} x1={-far} x2={780} state={onGen ? 'live' : lost ? 'batt' : 'live'} />);

  return (
    <svg className="pw-svg" viewBox={`0 0 ${PLATE_W} ${PLATE_H}`} aria-hidden="true">
      {runsA}
      {i === 2 ? (
        <>
          <Run y={B} x1={-far} x2={705} state="live" id="b1" />
          <Run y={B} x1={815} x2={PLATE_W + far} state="live" id="b2" />
        </>
      ) : (
        <Run y={B} x1={-far} x2={i === 3 ? 780 : PLATE_W + far} state="live" id="b" />
      )}
      <Tag y={A} text="A" />
      <Tag y={B} text="B" />

      {i === 0 && (
        <g>
          <Volt x={130} y={A - 14} text="13.8 kV" />
          <Volt x={130} y={B - 14} text="13.8 kV" />
          <Volt x={830} y={A - 14} text="480 V" />
          <Volt x={830} y={B - 14} text="480 V" />
          <Breaker x={290} y={A} open={aOut} />
          <Breaker x={290} y={B} />
          <Transformer x={600} y={A} dead={aOut} />
          <Transformer x={600} y={B} />
          <text className="pw-flag" x="290" y={A - 48} textAnchor="middle">
            {aOut ? l.dead : l.live}
          </text>
          {aOut && (
            <text className="pw-flag pw-flag-b" x="290" y={A - 66} textAnchor="middle">
              {l.open}
            </text>
          )}
          <Leader tx={580} ty={B + 38} />
        </g>
      )}

      {i === 1 && (
        <g>
          <Volt x={120} y={A - 14} text="480 V" />
          <Volt x={120} y={B - 14} text="480 V" />
          <Volt x={870} y={A - 14} text="480 V" />
          <Volt x={870} y={B - 14} text="480 V" />
          <Breaker x={235} y={A} open={aOut} />
          <Breaker x={235} y={B} />
          <Breaker x={765} y={A} />
          <Breaker x={765} y={B} />
          {[A, B].map((y, k) => (
            <g key={y} className="pw-sym" data-dead={k === 0 && aOut && !lost ? 'true' : undefined}>
              <rect x="350" y={y - 44} width="300" height="88" />
              <text className="pw-sym-t" x="368" y={y - 8}>
                UPS {k === 0 ? 'A' : 'B'}
              </text>
              <text className="pw-flag pw-flag-in" x="368" y={y + 26}>
                {k === 0 && lost ? l.hold : l.upsFull}
              </text>
              <Cell x={510} y={y} />
              <Cell x={530} y={y} />
              <Cell x={550} y={y} />
              <path d={`M584 ${y + 4}q10-22 20 0t20 0`} />
            </g>
          ))}
          <Leader tx={500} ty={B + 46} />
        </g>
      )}

      {i === 2 && (
        <g>
          <Volt x={120} y={A - 14} text="480 V" />
          <Volt x={120} y={B - 14} text="480 V" />
          <Volt x={900} y={A - 14} text="480 V" />
          <Volt x={900} y={B - 14} text="480 V" />
          <Breaker x={270} y={A} />
          <Breaker x={270} y={B} />
          {[A, B].map((y, k) => {
            const gy = k === 0 ? 140 : 430;
            const fromY = k === 0 ? y - 30 : y + 30;
            return (
              <g key={y}>
                <g className="pw-sym">
                  <circle cx="560" cy={gy} r="40" />
                  <text className="pw-sym-t pw-sym-g" x="560" y={gy + 12} textAnchor="middle">
                    G
                  </text>
                  <path d={`M600 ${gy}H790V${fromY}`} />
                  <rect x="705" y={y - 30} width="110" height="60" />
                  <text className="pw-sym-t" x="760" y={y + 9} textAnchor="middle">
                    {l.ats}
                  </text>
                </g>
              </g>
            );
          })}
          <text className="pw-flag" x="614" y="122">
            {onGen ? l.gen : lost ? l.genStart : l.genReady}
          </text>
          <text className="pw-flag pw-flag-b" x="614" y="102">
            GEN A
          </text>
          <text className="pw-flag" x="614" y="412">
            {l.genReady}
          </text>
          <text className="pw-flag pw-flag-b" x="614" y="392">
            GEN B
          </text>
          <Leader tx={518} ty={430} />
        </g>
      )}

      {i === 3 && (
        <g>
          <Volt x={130} y={A - 24} text="480 V" anchor="middle" />
          <Volt x={130} y={B - 24} text="480 V" anchor="middle" />
          <Volt x={520} y={A - 52} text="415/240 V" />
          <Volt x={520} y={B - 52} text="415/240 V" />
          {[A, B].map((y, k) => (
            <g key={y}>
              <path className="pw-bus" d={`M250 ${y}H400`} />
              <text className="pw-flag pw-flag-b" x="325" y={y + 28} textAnchor="middle">
                {k === 0 ? l.busA : l.busB}
              </text>
              <g className="pw-sym">
                <rect x="460" y={y - 30} width="120" height="60" />
                <text className="pw-sym-t" x="520" y={y + 9} textAnchor="middle">
                  PDU
                </text>
              </g>
            </g>
          ))}
          <Leader tx={540} ty={B + 34} />
          <RackElevation x={790} y={40} label={l.cabinet} live={l.live} />
        </g>
      )}

      <TitleBlock x={i === 3 ? 500 : 720} i={i} l={l} />
    </svg>
  );
}
