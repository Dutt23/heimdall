/**
 * TileGenerator - Generates deterministic synthetic tiles for testing
 *
 * Mirrors heimdall-core partition math in TypeScript for mock server.
 * Per billion-arch-redesign.md §3.3.1 and §7.1
 */

// Splitmix64 hash function - matches Rust implementation
function splitmix64(mut_x: bigint): bigint {
  mut_x = (mut_x ^ (mut_x >> 30n)) * 0xbf58476d1ce4e5b9n;
  mut_x = (mut_x ^ (mut_x >> 27n)) * 0x94d049bb133111ebn;
  return mut_x ^ (mut_x >> 31n);
}

// Base spacing constant (S0 = 26)
const S0 = 26;
const SCALE = 1_000_000; // Microunits scale

// Compute base spacing at a level
function baseSpacing(level: number): number {
  if (level >= S0) return 1;
  return Math.pow(2, S0 - level);
}

// Generate synthetic tags for an item
function generateTags(id: string, seed: number): Tag[] {
  const idHash = splitmix64(BigInt(seed));
  const idNum = Number(idHash & 0xffffffffn);

  const companies = ['acme', 'globex', 'initech', 'hooli', 'piedpiper'];
  const priorities = ['critical', 'high', 'medium', 'low'];
  const types = ['service', 'database', 'cache', 'queue', 'storage'];
  const statuses = ['active', 'inactive', 'deprecated', 'experimental'];

  const tags: Tag[] = [];

  // Company tag (30% probability)
  if ((idNum % 10) < 3) {
    tags.push({
      namespace: 'org',
      key: 'company',
      value: companies[idNum % companies.length]
    });
  }

  // Priority tag (50% probability)
  if ((idNum % 2) === 0) {
    tags.push({
      namespace: '',
      key: 'priority',
      value: priorities[(idNum >> 8) % priorities.length]
    });
  }

  // Type tag (70% probability)
  if ((idNum % 10) < 7) {
    tags.push({
      namespace: '',
      key: 'type',
      value: types[(idNum >> 16) % types.length]
    });
  }

  // Status tag (40% probability)
  if ((idNum % 5) < 2) {
    tags.push({
      namespace: '',
      key: 'status',
      value: statuses[(idNum >> 24) % statuses.length]
    });
  }

  return tags;
}

// Generate partition coordinates from partition ID
function partitionCoords(partitionId: bigint, level: number) {
  const h = splitmix64(partitionId);

  // Extract x, y from hash
  const x_u32 = Number(h & 0xffffffffn);
  const y_u32 = Number((h >> 32n) & 0xffffffffn);

  // Map to signed range
  let x = x_u32 - Math.pow(2, 31);
  let y = y_u32 - Math.pow(2, 31);

  // Snap to level spacing
  const snap = baseSpacing(level);
  x = Math.floor(x / snap) * snap;
  y = Math.floor(y / snap) * snap;

  // Apply jitter
  const j = splitmix64(partitionId);
  const jitter = snap / 64;
  const dx = (Number((j & 0xffn) >> 0n) - 128) * jitter;
  const dy = (Number((j >> 8n) & 0xffn) - 128) * jitter;

  return { x: x + dx, y: y + dy };
}

interface Tag {
  namespace: string;
  key: string;
  value: string;
}

interface TileItem {
  kind: 'PARTITION' | 'NODE';
  id: string;
  x: number;
  y: number;
  tags?: Tag[];
}

interface AggEdge {
  fromId: string;
  toId: string;
  weight: number;
}

interface TileBlob {
  level: number;
  tx: number;
  ty: number;
  items: TileItem[];
  aggEdges: AggEdge[];
  truncated: boolean;
}

interface TileBudget {
  maxItemsPerTile: number;
  maxAggEdgesPerTile: number;
  maxBytesPerTile: number;
}

export class TileGenerator {
  /**
   * Generate a synthetic tile with deterministic content
   */
  generateTile(
    graphId: string,
    viewId: string,
    level: number,
    tx: number,
    ty: number,
    budget: TileBudget
  ): TileBlob {
    const items: TileItem[] = [];
    let truncated = false;

    // Generate 3-5 partitions per tile deterministically
    const seed = (tx * 1000000 + ty * 1000 + level) >>> 0;
    const partitionCount = 3 + (seed % 3); // 3-5 partitions

    for (let i = 0; i < partitionCount; i++) {
      if (items.length >= budget.maxItemsPerTile) {
        truncated = true;
        break;
      }

      // Generate deterministic partition ID
      const partId = BigInt((seed + i * 999) >>> 0);
      const coords = partitionCoords(partId, level);

      // Add partition as tile item
      const partIdNum = Number(partId);
      items.push({
        kind: 'PARTITION',
        id: `part_${partId}`,
        x: coords.x / SCALE,
        y: coords.y / SCALE,
        tags: generateTags(`part_${partId}`, partIdNum)
      });

      // Add 2-3 representative nodes per partition
      const repCount = 2 + (i % 2);
      const repBudget = Math.min(repCount, budget.maxItemsPerTile - items.length);

      for (let j = 0; j < repBudget; j++) {
        const angle = (j / repCount) * Math.PI * 2;
        const radius = baseSpacing(level) / (4 * SCALE);
        const repX = coords.x / SCALE + radius * Math.cos(angle);
        const repY = coords.y / SCALE + radius * Math.sin(angle);
        const nodeId = `node_${partId}_${j}`;
        const nodeSeed = partIdNum + j;

        items.push({
          kind: 'NODE',
          id: nodeId,
          x: repX,
          y: repY,
          tags: generateTags(nodeId, nodeSeed)
        });
      }
    }

    return {
      level,
      tx,
      ty,
      items,
      aggEdges: [], // Placeholder - aggregated edges not implemented yet
      truncated
    };
  }

  /**
   * Get child partitions of a given partition
   */
  getPartitionChildren(partitionId: string): string[] {
    // Generate 10 deterministic children
    const id = BigInt(partitionId.replace('part_', '') || '0');
    const children: string[] = [];

    for (let i = 0; i < 10; i++) {
      const childId = splitmix64(id ^ BigInt(i * 0x1000));
      children.push(`part_${childId}`);
    }

    return children;
  }

  /**
   * Get representative nodes for a partition
   */
  getRepresentatives(partitionId: string): string[] {
    const id = BigInt(partitionId.replace('part_', '') || '0');
    const reps: string[] = [];

    // Generate 5 representative nodes
    for (let i = 0; i < 5; i++) {
      const nodeId = splitmix64(id ^ BigInt(i * 0x2000));
      reps.push(`node_${nodeId}`);
    }

    return reps;
  }
}
