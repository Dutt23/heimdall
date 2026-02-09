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

const start = async () => {
  try {
    await app.listen({ port: 3001, host: '127.0.0.1' });
    console.log('Mock server running at http://localhost:3001');
  } catch (err) {
    app.log.error(err);
    process.exit(1);
  }
};

start();
