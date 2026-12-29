import { LEADING, type InkItem, type Item, type TextItem } from '@/lib/toolbox/pdf/edits';
import { layLine, type Piece } from '@/lib/toolbox/pdf/layout';
import { strokePath } from '@/lib/toolbox/pdf/stroke';
import { cssFamily, faceNow, metricsOf } from './fonts';
import type { Session } from './session';

const degrees = (angle: number) => (angle * 180) / Math.PI;

function PieceView({ piece, item, source, session }: { piece: Piece; item: TextItem; source: string; session: Session }) {
  const { size } = item;
  const own = { fontFamily: cssFamily(item.family), fontWeight: item.bold ? 700 : 400, fontStyle: item.italic ? 'italic' : 'normal', whiteSpace: 'pre' } as const;
  if (piece.by === 'browser') {
    return (
      <text x={(item.rtl ? piece.x + piece.width : piece.x) * size} fontSize={size} direction={item.rtl ? 'rtl' : 'ltr'} style={{ ...own, letterSpacing: item.tracking * size }}>
        {piece.text}
      </text>
    );
  }
  if (piece.by === 'own' && piece.letters.every((l) => session.canDraw(source, l.font) && l.drawnBy)) {
    let { x } = piece;
    return (
      <>
        {piece.letters.map((letter, i) => {
          const at = x;
          x += letter.advance + item.tracking;
          return (
            <text key={i} x={at * size} fontSize={size} style={{ fontFamily: `"${letter.font}"`, whiteSpace: 'pre' }}>
              {letter.drawnBy}
            </text>
          );
        })}
      </>
    );
  }
  return (
    <text x={piece.x * size} fontSize={size} textLength={piece.width * size} style={own}>
      {piece.text}
    </text>
  );
}

export function TextView({ item, source, session }: { item: TextItem; source: string; session: Session }) {
  const face = faceNow(item);
  const own = item.own !== null ? (session.faces(source).get(item.own) ?? null) : null;
  return (
    <g transform={`translate(${item.x} ${item.y}) rotate(${degrees(item.angle)})`} fill={item.color}>
      {face &&
        item.text.split('\n').map((line, row) => {
          const { pieces, width } = layLine(line, { font: face, own, measure: (t) => metricsOf(t, item).width }, item);
          return (
            <g key={row} transform={`translate(${item.rtl ? -width * item.size * item.stretch : 0} ${row * LEADING * item.size}) scale(${item.stretch} 1)`}>
              {pieces.map((piece, i) => (
                <PieceView key={i} piece={piece} item={item} source={source} session={session} />
              ))}
            </g>
          );
        })}
    </g>
  );
}

export function InkView({ item }: { item: Omit<InkItem, 'id' | 'kind'> }) {
  const square = item.shape === 'box';
  const d = item.strokes
    .map((s) => {
      const [a, b] = s;
      return square && a && b ? `M${a.x} ${a.y}H${b.x}V${b.y}H${a.x}Z` : strokePath(s, true);
    })
    .join('');
  return (
    <path
      d={d}
      fill="none"
      stroke={item.color}
      strokeWidth={item.width}
      strokeLinecap={square ? 'butt' : 'round'}
      strokeLinejoin={square ? 'miter' : 'round'}
      style={item.shape === 'marker' ? { mixBlendMode: 'multiply' } : undefined}
    />
  );
}

export function ItemView({ item, source, session }: { item: Item; source: string; session: Session }) {
  if (item.kind === 'text') return <TextView item={item} source={source} session={session} />;
  if (item.kind === 'ink') return <InkView item={item} />;
  const turn = `rotate(${degrees(item.angle)} ${item.x + item.width / 2} ${item.y + item.height / 2})`;
  const box = { x: item.x, y: item.y, width: item.width, height: item.height, transform: turn };
  if (item.kind === 'picture') return <image href={session.pictures.get(item.source)?.url} preserveAspectRatio="none" {...box} />;
  return item.black ? <rect {...box} fill="#000000" /> : null;
}
