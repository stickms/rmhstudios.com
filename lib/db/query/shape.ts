/**
 * The shape of a call: its arguments with every value taken out.
 *
 * `{ where: { id: 'a' }, take: 20 }` and `{ where: { id: 'b' }, take: 50 }` have one shape, so they share one SQL text
 * and one row mapper. The walk below makes the shape's key and the list of values; on a shape not seen before it is run
 * once more to make the template the compiler reads, in which each value is a `Slot`.
 */
import { JsonSentinel } from '../json';
import { type ColumnMeta, type ModelMeta, modelOf } from './meta';

/** Where a value goes. */
export class Slot {
  constructor(readonly index: number) {}
}

/** An object of the caller's, or of a template. types.ts has checked it where the call is written; here it is read. */
export type Node = Record<string, unknown>;

export interface Select {
  select?: Node | undefined;
  include?: Node | undefined;
  omit?: Node | undefined;
}
interface AnyArgs extends Select {
  where?: Node | undefined;
  cursor?: Node | undefined;
  data?: Node | undefined;
  create?: Node | undefined;
  update?: Node | undefined;
  having?: Node | undefined;
  orderBy?: Node | Node[] | undefined;
  distinct?: string | string[] | undefined;
  by?: string | string[] | undefined;
  [name: string]: unknown;
}
/** What an operation, or a relation inside one, was called with. */
export interface Args extends AnyArgs {
  take?: number | undefined;
  skip?: number | undefined;
}
/** `Args` with every value a `Slot`. A negative `take` is `{ back }`. */
export interface Template extends AnyArgs {
  take?: Slot | { back: Slot | undefined } | undefined;
  skip?: Slot | undefined;
}

/** Where a negative `take` puts its size, when it is one. */
export const backOf = ({ take }: Template): Slot | undefined => (take instanceof Slot ? undefined : take?.back);

export const isPlain = (value: unknown): value is Node => {
  if (value === null || typeof value !== 'object') return false;
  const proto = Object.getPrototypeOf(value);
  return proto === Object.prototype || proto === null;
};

const LOGIC = new Set(['AND', 'OR', 'NOT']);
export const DATA_OPS = new Set(['set', 'increment', 'decrement', 'multiply', 'divide', 'push', 'unset']);
const AGGREGATES = new Set(['_count', '_sum', '_avg', '_min', '_max']);

/** An object that says how to change a column, not a JSON value to store in it. */
export const isDataOp = (column: ColumnMeta, value: unknown): value is Node => {
  if (column.kind === 'json' || !isPlain(value)) return false;
  for (const key in value) if (!DATA_OPS.has(key)) return false;
  return true;
};

export class ShapeWalk {
  key = '';
  readonly values: unknown[] = [];
  constructor(private readonly build: boolean) {}

  private slot(value: unknown): Slot | undefined {
    this.values.push(value);
    return this.build ? new Slot(this.values.length - 1) : undefined;
  }

  /** @returns the template, when building. */
  args(model: ModelMeta, args: Args): Template {
    const out: Template = {};
    for (const key in args) {
      const value = args[key];
      if (value === undefined) continue;
      this.key += `;${key}`;
      switch (key) {
        case 'where':
        case 'cursor':
          out[key] = this.where(model, value) as Node;
          break;
        case 'data':
        case 'create':
        case 'update':
          out[key] = this.data(model, value as Node);
          break;
        case 'select':
        case 'include':
          out[key] = this.selection(model, value as Node);
          break;
        case 'take': {
          // The sign turns the order round, so it is part of the shape.
          const take = value as number;
          this.key += take < 0 ? '-' : '+';
          out[key] = take < 0 ? { back: this.slot(-take) } : this.slot(take);
          break;
        }
        case 'skip':
          out[key] = this.slot(value);
          break;
        case 'having':
          out[key] = this.having(model, value) as Node;
          break;
        default:
          // orderBy, distinct, by, omit and the aggregates name columns and directions, never values.
          this.key += JSON.stringify(value);
          out[key] = value;
      }
    }
    return out;
  }

  private selection(model: ModelMeta, node: Node): Node {
    const out: Node = {};
    this.key += '{';
    for (const key in node) {
      const value = node[key];
      if (!value) continue;
      this.key += `${key},`;
      if (value === true) out[key] = true;
      else if (key === '_count') {
        const counted = (value as { select: Node }).select;
        const select: Node = {};
        this.key += '{';
        for (const name in counted) {
          const one = counted[name];
          if (!one) continue;
          this.key += `${name},`;
          const relation = model.relations.get(name);
          select[name] = one === true || !relation ? true : this.args(modelOf(relation.target), one as Args);
        }
        this.key += '}';
        out[key] = { select };
      } else {
        const relation = model.relations.get(key);
        if (!relation) throw new Error(`${model.label} has no relation "${key}"`);
        out[key] = this.args(modelOf(relation.target), value as Args);
      }
    }
    this.key += '}';
    return out;
  }

  /** @returns the template of a condition, or of a list of them. */
  where(model: ModelMeta, node: unknown): unknown {
    if (node === null || node === undefined) return node;
    if (Array.isArray(node)) {
      this.key += '[';
      const out = node.map((one: unknown) => (this.key += ',', this.where(model, one ?? {})));
      this.key += ']';
      return out;
    }
    const out: Node = {};
    this.key += '{';
    for (const key in node) {
      const value = (node as Node)[key];
      if (value === undefined) continue;
      this.key += `${key}:`;
      if (LOGIC.has(key)) {
        out[key] = this.where(model, value);
        continue;
      }
      const column = model.columns.get(key);
      if (column) {
        out[key] = this.filter(column, value);
        continue;
      }
      const relation = model.relations.get(key);
      if (relation) {
        out[key] = this.relationFilter(modelOf(relation.target), value as Node | null);
        continue;
      }
      // A compound unique, `{ userId_postId: { userId, postId } }`.
      if (!isPlain(value)) throw new Error(`${model.label} has no field "${key}"`);
      out[key] = this.where(model, value);
    }
    this.key += '}';
    return out;
  }

  private relationFilter(target: ModelMeta, value: Node | null): unknown {
    if (value === null) {
      this.key += 'null';
      return null;
    }
    const out: Node = {};
    let quantified = false;
    for (const op of ['some', 'every', 'none', 'is', 'isNot']) {
      if (value[op] === undefined || target.columns.has(op)) continue;
      quantified = true;
      this.key += `${op}:`;
      if (value[op] === null) this.key += 'null';
      out[op] = value[op] === null ? null : this.where(target, value[op]);
    }
    return quantified ? out : this.where(target, value);
  }

  filter(column: ColumnMeta, value: unknown): unknown {
    if (value === null) {
      this.key += 'null,';
      return null;
    }
    if (value instanceof JsonSentinel) {
      this.key += `${value.name},`;
      return value;
    }
    if (!isPlain(value)) {
      this.key += '?,';
      return this.slot(value);
    }
    const out: Node = {};
    this.key += '{';
    for (const op in value) {
      const operand = value[op];
      if (operand === undefined) continue;
      this.key += `${op}:`;
      if (op === 'mode') {
        this.key += JSON.stringify(operand);
        out[op] = operand;
      } else if (AGGREGATES.has(op) || (op === 'not' && column.kind !== 'json')) out[op] = this.filter(column, operand);
      else if (op === 'isEmpty') {
        this.key += Boolean(operand);
        out[op] = operand;
      } else if (operand === null) {
        this.key += 'null,';
        out[op] = null;
      } else if (operand instanceof JsonSentinel) {
        this.key += `${operand.name},`;
        out[op] = operand;
      } else {
        this.key += '?,';
        out[op] = this.slot(operand);
      }
    }
    this.key += '}';
    return out;
  }

  private having(model: ModelMeta, node: unknown): unknown {
    if (Array.isArray(node)) return node.map((one: unknown) => (this.key += ',', this.having(model, one)));
    const out: Node = {};
    this.key += '{';
    for (const key in node as Node) {
      const value = (node as Node)[key];
      if (value === undefined) continue;
      this.key += `${key}:`;
      out[key] = LOGIC.has(key) ? this.having(model, value) : this.filter(model.columns.get(key)!, value);
    }
    this.key += '}';
    return out;
  }

  data(model: ModelMeta, node: Node): Node {
    const out: Node = {};
    this.key += '{';
    for (const key in node) {
      const value = node[key];
      if (value === undefined) continue;
      const column = model.columns.get(key);
      if (!column) throw new Error(`${model.label} has no column "${key}"`);
      this.key += `${key}:`;
      if (isDataOp(column, value)) {
        const op: Node = {};
        for (const name in value) {
          if (value[name] === undefined) continue;
          this.key += `${name},`;
          op[name] = this.slot(value[name]);
        }
        out[key] = op;
      } else {
        out[key] = this.slot(value);
      }
    }
    this.key += '}';
    return out;
  }
}
