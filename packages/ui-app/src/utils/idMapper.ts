/**
 * ID Mapper: Bidirectional conversion between string and u64 IDs
 *
 * The WASM spatial index uses u64 IDs, but our tiles use string IDs like
 * "partition:123" or "node:456". This mapper provides deterministic hashing
 * to convert between the two formats.
 *
 * Uses a simple deterministic hash function to ensure the same string always
 * maps to the same u64, so we can store only u64 in WASM and map back to
 * strings when needed.
 */

/**
 * Deterministic hash function: string → u64
 * Uses polynomial rolling hash (similar to Java's String.hashCode())
 * but extended to u64 space.
 *
 * Same input always produces same output (deterministic).
 * Collisions are possible but rare for typical ID strings.
 */
function hashStringToU64(str: string): bigint {
  let hash = 0n
  for (let i = 0; i < str.length; i++) {
    hash = (hash * 31n + BigInt(str.charCodeAt(i))) & 0xFFFFFFFFFFFFFFFFn
  }
  return hash
}

/**
 * Bidirectional ID mapper for converting between string and u64 formats
 */
export class IdMapper {
  private stringToU64: Map<string, bigint> = new Map()
  private u64ToString: Map<bigint, string> = new Map()
  private collisions: Map<string, string[]> = new Map() // For debugging

  /**
   * Register a string ID and get its u64 equivalent
   * If already registered, returns the cached u64
   */
  register(stringId: string): bigint {
    if (this.stringToU64.has(stringId)) {
      return this.stringToU64.get(stringId)!
    }

    const u64Id = hashStringToU64(stringId)

    // Check for collisions
    if (this.u64ToString.has(u64Id) && this.u64ToString.get(u64Id) !== stringId) {
      const existing = this.u64ToString.get(u64Id)!
      const key = `${existing} <-> ${stringId}`
      if (!this.collisions.has(key)) {
        console.warn(
          `[IdMapper] Hash collision detected: "${existing}" and "${stringId}" both hash to ${u64Id}. ` +
          `This should be extremely rare and indicates a hash function problem.`
        )
        this.collisions.set(key, [existing, stringId])
      }
      return u64Id // Still return it, but collision is logged
    }

    this.stringToU64.set(stringId, u64Id)
    this.u64ToString.set(u64Id, stringId)
    return u64Id
  }

  /**
   * Get the string ID for a given u64 ID
   * Returns undefined if not registered
   */
  getString(u64Id: bigint): string | undefined {
    return this.u64ToString.get(u64Id)
  }

  /**
   * Get the u64 ID for a given string ID
   * Returns undefined if not registered
   */
  getU64(stringId: string): bigint | undefined {
    return this.stringToU64.get(stringId)
  }

  /**
   * Check if a u64 ID is registered
   */
  hasU64(u64Id: bigint): boolean {
    return this.u64ToString.has(u64Id)
  }

  /**
   * Check if a string ID is registered
   */
  hasString(stringId: string): boolean {
    return this.stringToU64.has(stringId)
  }

  /**
   * Get the number of registered IDs
   */
  size(): number {
    return this.stringToU64.size
  }

  /**
   * Clear all registered IDs (useful for testing)
   */
  clear(): void {
    this.stringToU64.clear()
    this.u64ToString.clear()
    this.collisions.clear()
  }

  /**
   * Get collision statistics (for debugging)
   */
  getCollisions(): Map<string, string[]> {
    return new Map(this.collisions)
  }
}
