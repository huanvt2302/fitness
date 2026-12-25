/**
 * What a form sends: only what the person changed in it, because another phone may have changed the rest. What
 * was sent once is sent every time. After a lost answer the server may have it, also when it was changed back.
 */
export class Changes<T extends object> {
  #sent = new Set<keyof T>();

  constructor(private start: T) {}

  of(now: T): { [K in keyof T]: T[K] | null } {
    const result = { ...now } as { [K in keyof T]: T[K] | null };
    for (const key of Object.keys(now) as (keyof T)[]) {
      if (String(now[key]) !== String(this.start[key])) this.#sent.add(key);
      if (!this.#sent.has(key)) result[key] = null;
    }
    return result;
  }

  /** After the server named its values: what the person changed here stays, and the rest follows the server. */
  follow(server: T, now: T): T {
    const mine = this.of(now);
    this.start = server;
    this.#sent.clear();
    const result = { ...server };
    for (const key of Object.keys(server) as (keyof T)[]) if (mine[key] !== null) result[key] = now[key];
    return result;
  }
}
