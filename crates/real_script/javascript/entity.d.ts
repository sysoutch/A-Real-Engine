  /** Whether an object that was kept in a variable is still in the game. */
  readonly exists: boolean;
  /**
   * Another script of the object, or null: `other.script(Health)` with its
   * class, or `other.script("health")` with the name of its file.
   */
  script<T extends Script>(type: new () => T): T | null;
  script(name: string): any;
  /**
   * Calls a function in all scripts of the object that have it. Scripts in
   * other languages are told a moment later.
   */
  send(name: string, ...values: unknown[]): void;
  toString(): string;
