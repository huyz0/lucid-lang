import type { Size, Link } from "./diagram.ts";
import type { Point, Position, Layout } from "./position-rules.ts";
export type { Point, Size, Link };
export type Positions = Map<string, Position>;
export interface Port extends Partial<Point> {
  ref?: string;
  group?: string;
  side?: string;
  percent?: number;
  auto?: boolean;
}
export interface Terminal extends Point {
  dx: number;
  dy: number;
}
export interface Rect extends Size, Point {}
export interface Cluster extends Rect {
  key: string;
  members: number[];
  count: number;
  title: string;
  path: string[];
  depth: number;
  headerX?: number;
  headerWidth?: number;
}
export interface Box extends Rect {
  key: string;
  parents: string[];
  priority: number;
  children?: Box[];
  members?: number[];
  sites?: Port[];
  ownerId?: string;
}
export interface Edge extends Rect {
  points: Point[];
  bends?: Point[];
  sections?: number[];
  manualLabel?: boolean;
}
export interface Base extends Size {
  nodes: Rect[];
  clusters: Cluster[];
  edges: Edge[];
  left?: number;
  top?: number;
}
export interface Drawing extends Base {
  nodes: Box[];
  clusters: (Box & Cluster)[];
  keys: string[];
  siteBoxes: Map<string, Box>;
}
export interface LayoutSession extends Layout {
  base?: Base;
  drawing?: Drawing;
  origin?: DOMMatrix;
}
export interface Session extends LayoutSession {
  base: Base;
  drawing: Drawing;
  origin?: DOMMatrix;
}
export type Rename = { ref: string; next: string };
export type Finish = (
  scale: number,
  before: DOMMatrix,
  committed: boolean,
  rename?: Rename,
) => void;
export type Preview = (positions: Positions) => void;
export type Crosses = (a: Point, b: Point, n: Rect) => boolean;
