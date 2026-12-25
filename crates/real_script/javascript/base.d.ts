/** A place, a direction or a size. Calculations return a new vector and change nothing. */
declare class Vector {
  constructor(x?: number, y?: number, z?: number);
  x: number;
  y: number;
  z: number;
  plus(other: Vector): Vector;
  minus(other: Vector): Vector;
  /** Times a number, or part by part with a vector. */
  times(by: number | Vector): Vector;
  /** Divided by a number, or part by part by a vector. */
  dividedBy(by: number | Vector): Vector;
  negated(): Vector;
  equals(other: Vector): boolean;
  length(): number;
  /** The same direction with a length of 1. */
  normalized(): Vector;
  dot(other: Vector): number;
  cross(other: Vector): Vector;
  distance(other: Vector): number;
  /** The place that is `part` (0 to 1) of the way to `other`. */
  lerp(other: Vector, part: number): Vector;
  /** The same direction, but not longer than this. */
  limited(longest: number): Vector;
  copy(): Vector;
  toString(): string;
}

/** Makes a vector: `vec(1, 2, 3)`. What is left out is 0. */
declare function vec(x?: number, y?: number, z?: number): Vector;

/** Shows values in the console. */
declare function print(...values: unknown[]): void;

declare const console: {
  log(...values: unknown[]): void;
  info(...values: unknown[]): void;
  debug(...values: unknown[]): void;
  warn(...values: unknown[]): void;
  error(...values: unknown[]): void;
};

/** What scripts get if they use the engine in a wrong way. */
declare class ScriptError extends Error {}

/** Something that a script does later. End it with `this.cancel(task)`. */
interface Task {}

/** How a change goes from 0 to 1. `back` goes a little too far and comes back. */
type Ease = "smooth" | "linear" | "in" | "out" | "back" | "bounce";

/** The base of every script: `export default class Player extends Script { … }`. */
declare class Script {
  /** The object that this script belongs to. There from `start` on, not in fields. */
  readonly entity: Entity;

  /** Once, before the first update. */
  start?(): void;
  /** Every frame, with the seconds since the last one. */
  update?(dt: number): void;
  /** 60 times a second, before each physics step. Move physics objects here. */
  fixedUpdate?(dt: number): void;
  /** Something started touching this object, or entered its sensor. */
  onTouch?(other: Entity): void;
  /** It stopped touching. */
  onLeave?(other: Entity): void;
  /** The object came to the goal of `walkTo`, or to what its NavAgent follows. */
  onArrive?(): void;
  /** A button of the interface was pressed: this object, or one inside of it. */
  onClick?(button: Entity): void;
  /** The player moved a slider: this object, or one inside of it. */
  onChange?(bar: Entity, value: number): void;
  /** The player turned a switch, a checkbox or a tab on or off. */
  onToggle?(part: Entity, on: boolean): void;
  /** The player chose another option, counted from 0. */
  onChoose?(part: Entity, index: number, text: string): void;
  /** The player changed the text of a field. */
  onType?(field: Entity, text: string): void;
  /** The player ended writing with Enter. */
  onSubmit?(field: Entity, text: string): void;
  /** The player closed a window. */
  onClose?(window: Entity): void;
  /** An animation that does not repeat is over. */
  onAnimationEnd?(name: string): void;

  /** Calls a function once, after some seconds. */
  after(seconds: number, run: (this: this) => void): Task;
  /** Calls a function again and again. */
  every(seconds: number, run: (this: this) => void): Task;
  /**
   * Runs a function that can wait: `yield 0.5` waits half a second, and `yield`
   * alone until the next frame.
   */
  task(run: ((this: this, self: this) => Iterator<number | void, unknown>) | Iterator<number | void, unknown>): Task;
  /** Calls a function every frame with a number that goes from 0 to 1. */
  tween(seconds: number, run: (part: number) => void, options?: { ease?: Ease; done?: () => void }): Task;
  /** Ends what `after`, `every`, `task` or `tween` started. */
  cancel(task: Task | null | undefined): void;
}
