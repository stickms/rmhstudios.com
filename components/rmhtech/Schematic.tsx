/**
 * Hand-drawn schematics for the datasheets, one per model, in currentColor so the page's ink and accent decide the
 * colour: the RC circuit of the leaky neuron, the phase plane of the two-variable one, the conductance circuit of the
 * axon, a chain of cylinders for the cable, and the sigmoid with a recurrent loop for the population. `CableTree` is the
 * index column's figure for the compartmental page: a tree whose active compartment follows the paragraph being read.
 */
import { useTranslation } from 'react-i18next';
import type { ModelId } from '@/lib/adaptive-intelligence/models';

const S = { fill: 'none', stroke: 'currentColor', strokeWidth: 1.5, strokeLinecap: 'round', strokeLinejoin: 'round' } as const;

function Resistor({ x, y }: { x: number; y: number }) {
  return <path {...S} d={`M${x} ${y}v8l5 4-10 8 10 8-10 8 5 4v8`} />;
}

export function Schematic({ id }: { id: ModelId }) {
  const { t } = useTranslation('c-rmhtech');
  const alt: Record<ModelId, string> = {
    lif: t('sch.lif', {
      defaultValue: 'Circuit: a current source charging a capacitor in parallel with a resistor, and a threshold that resets it.',
    }),
    izhikevich: t('sch.izh', {
      defaultValue: 'Sketch of the phase plane: a parabola, a straight line and the loop a spiking neuron traces between them.',
    }),
    'hodgkin-huxley': t('sch.hh', {
      defaultValue: 'Circuit: a membrane capacitor in parallel with sodium, potassium and leak conductances, each with its own battery.',
    }),
    multicompartment: t('sch.mc', {
      defaultValue: 'A dendrite cut into cylinders, each coupled to the next, ending in a soma.',
    }),
    rate: t('sch.rate', {
      defaultValue: 'A population drawn as one node with a loop back to itself, and the sigmoid it applies to its input.',
    }),
  };
  return (
    <svg className="ai-sch" viewBox="0 0 240 170" role="img" aria-label={alt[id]}>
      {id === 'lif' && (
        <g>
          <path {...S} d="M20 20H210M20 150H210" />
          <circle {...S} cx={40} cy={85} r={16} />
          <path {...S} d="M40 20v49M40 101v49M40 74v22M34 82l6-8 6 8" />
          <path {...S} d="M100 20v52M86 72h28M86 82h28M100 82v68" />
          <Resistor x={160} y={20} />
          <path {...S} d="M160 112v38" />
          <path {...S} d="M210 20v14M210 150v-14M198 34h24M198 40h24" strokeDasharray="0" />
          <text x={104} y={64}>C</text>
          <text x={168} y={78}>R</text>
          <text x={46} y={64}>I</text>
        </g>
      )}
      {id === 'izhikevich' && (
        <g>
          <path {...S} d="M24 150V16M24 150H220" />
          <path {...S} d="M40 30Q120 190 210 30" strokeDasharray="5 3" />
          <path {...S} d="M30 130L212 40" strokeDasharray="1 4" />
          <path {...S} d="M70 118c20-30 50-40 76-30s30 35 6 44-60-4-82-14M146 88l-6 2 4 6" />
          <text x={196} y={162}>v</text>
          <text x={10} y={22}>u</text>
        </g>
      )}
      {id === 'hodgkin-huxley' && (
        <g>
          <path {...S} d="M20 20H220M20 150H220" />
          <path {...S} d="M36 20v52M22 72h28M22 82h28M36 82v68" />
          {[84, 132, 180].map((x, i) => (
            <g key={x}>
              <path {...S} d={`M${x} 20v10l5 3-10 6 10 6-10 6 5 3v8`} />
              <path {...S} d={`M${x} 88v14M${x - 8} 102h16M${x - 4} 108h8M${x} 108v42`} />
              <text x={x - 8} y={166 - 6}>{['Na', 'K', 'L'][i]}</text>
            </g>
          ))}
          <text x={40} y={68}>C</text>
        </g>
      )}
      {id === 'multicompartment' && (
        <g>
          {[0, 1, 2, 3].map((i) => (
            <g key={i}>
              <rect {...S} x={18 + i * 42} y={64} width={34} height={42} rx={6} />
              <path {...S} d={`M${52 + i * 42} 85h8`} />
            </g>
          ))}
          <circle {...S} cx={202} cy={85} r={24} />
          <path {...S} d="M32 64V40M74 64V32M116 64V44" />
        </g>
      )}
      {id === 'rate' && (
        <g>
          <circle {...S} cx={56} cy={80} r={26} />
          <path {...S} d="M44 56C40 20 76 20 70 56M70 56l-2-8M70 56l-8-4" />
          <path {...S} d="M82 80h34M110 74l8 6-8 6" />
          <path {...S} d="M130 140V40M130 140H224M138 128C170 126 176 60 216 54" />
          <text x={42} y={84}>r</text>
        </g>
      )}
    </svg>
  );
}

const NODES: { x: number; y: number; to: number }[] = [
  { x: 100, y: 20, to: -1 },
  { x: 100, y: 62, to: 0 },
  { x: 60, y: 104, to: 1 },
  { x: 140, y: 104, to: 1 },
  { x: 40, y: 146, to: 2 },
  { x: 80, y: 146, to: 2 },
];

/** The cable as a tree of compartments. `active` is the index to highlight (the soma is 0). */
export function CableTree({ active }: { active: number }) {
  const { t } = useTranslation('c-rmhtech');
  return (
    <svg
      className="ai-tree"
      viewBox="0 0 200 170"
      role="img"
      aria-label={t('sch.tree', {
        defaultValue: 'A dendritic tree of six compartments with the soma at the top; the one being described is highlighted.',
      })}
    >
      {NODES.map((n, i) =>
        n.to >= 0 ? <path key={`e${i}`} d={`M${n.x} ${n.y}L${NODES[n.to]!.x} ${NODES[n.to]!.y}`} className="ai-tree-edge" /> : null,
      )}
      {NODES.map((n, i) => (
        <rect
          key={i}
          x={n.x - 9}
          y={n.y - 9}
          width={18}
          height={18}
          rx={i === 0 ? 9 : 3}
          className={`ai-tree-node${i === active % NODES.length ? ' is-on' : ''}`}
        />
      ))}
    </svg>
  );
}
