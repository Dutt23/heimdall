import Fastify from 'fastify';
import cors from '@fastify/cors';
import { TileGenerator } from './tile-generator.js';

const app = Fastify({
  logger: {
    level: 'info'
  }
});

await app.register(cors, {
  origin: true,
});

// Initialize tile generator for synthetic data
const tileGen = new TileGenerator();

app.get('/health', async () => {
  return { status: 'ok', timestamp: new Date().toISOString() };
});

// POST /v1/tiles:batchGet - Get tile blobs for batch of coordinates
app.post<{
  Body: {
    graphId: string;
    viewId: string;
    level: number;
    tiles: Array<{ tx: number; ty: number }>;
    budget?: { maxItemsPerTile: number; maxAggEdgesPerTile: number; maxBytesPerTile: number };
  }
}>('/v1/tiles:batchGet', async (request) => {
  const { graphId, viewId, level, tiles, budget } = request.body;

  if (!graphId || !viewId || level === undefined || !Array.isArray(tiles)) {
    return { error: 'Missing required fields' };
  }

  const defaultBudget = {
    maxItemsPerTile: 1500,
    maxAggEdgesPerTile: 800,
    maxBytesPerTile: 512_000,
    ...budget
  };

  const tileBlobs = tiles.map(tile =>
    tileGen.generateTile(graphId, viewId, level, tile.tx, tile.ty, defaultBudget)
  );

  return {
    asOfTs: Date.now(),
    tiles: tileBlobs
  };
});

// GET /v1/partitions/:id/children - Get child partitions
app.get<{
  Params: { id: string }
}>('/v1/partitions/:id/children', async (request) => {
  const { id } = request.params;
  const children = tileGen.getPartitionChildren(id);
  return children;
});

// GET /v1/partitions/:id/representatives - Get top-K representatives
app.get<{
  Params: { id: string }
}>('/v1/partitions/:id/representatives', async (request) => {
  const { id } = request.params;
  const reps = tileGen.getRepresentatives(id);
  return reps;
});

// POST /v1/tags:upsert - Update node tags (stub - Phase 5C)
app.post<{
  Body: {
    nodeId: string;
    tags: Array<{ namespace: string; key: string; value: string }>;
  }
}>('/v1/tags:upsert', async (request) => {
  const { nodeId, tags } = request.body;

  if (!nodeId || !Array.isArray(tags)) {
    return { error: 'Missing required fields' };
  }

  // Stub implementation - just echo back the tags
  // In Phase 5C+, this would persist tags and notify indexer
  return {
    nodeId,
    tags,
    updatedAt: new Date().toISOString()
  };
});

// GET /v1/tags:search - Search and autocomplete tags (stub - Phase 5C)
app.get<{
  Querystring: { q: string; limit?: string }
}>('/v1/tags:search', async (request) => {
  const { q, limit } = request.query;
  const maxLimit = Math.min(parseInt(limit || '20'), 50);

  if (!q || q.length === 0) {
    return { tags: [] };
  }

  // Stub implementation - generate matching tags
  const tagPatterns = [
    { namespace: 'org', key: 'company', values: ['acme', 'globex', 'initech', 'hooli', 'piedpiper'] },
    { namespace: '', key: 'priority', values: ['critical', 'high', 'medium', 'low'] },
    { namespace: '', key: 'type', values: ['service', 'database', 'cache', 'queue', 'storage'] },
    { namespace: '', key: 'status', values: ['active', 'inactive', 'deprecated', 'experimental'] }
  ];

  const results = [];
  const searchLower = q.toLowerCase();

  for (const pattern of tagPatterns) {
    for (const value of pattern.values) {
      const tagStr = pattern.namespace
        ? `${pattern.namespace}:${pattern.key}=${value}`
        : `${pattern.key}=${value}`;

      if (tagStr.toLowerCase().includes(searchLower)) {
        results.push({
          namespace: pattern.namespace,
          key: pattern.key,
          value
        });

        if (results.length >= maxLimit) {
          return { tags: results };
        }
      }
    }
  }

  return { tags: results };
});

const start = async () => {
  try {
    await app.listen({ port: 4000, host: '127.0.0.1' });
    console.log('Mock server running at http://localhost:4000');
  } catch (err) {
    app.log.error(err);
    process.exit(1);
  }
};

start();
