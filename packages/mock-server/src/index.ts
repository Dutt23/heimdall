import Fastify from 'fastify';
import cors from '@fastify/cors';
import { SyntheticGraph } from './graph.js';

const app = Fastify({
  logger: {
    level: 'info'
  }
});

await app.register(cors, {
  origin: true,
});

// Initialize synthetic graph
const graph = new SyntheticGraph(10000);
const summary = graph.getSummary();
console.log('Generated synthetic graph:', summary);

app.get('/health', async () => {
  return { status: 'ok', timestamp: new Date().toISOString() };
});

// Graph summary endpoint
app.get('/graph/summary', async () => {
  return graph.getSummary();
});

// Graph metadata endpoint - returns detailed chunk metadata with bounds and edge counts
app.get('/graph/metadata', async () => {
  const metadata = graph.getMetadata();
  console.log(`[Server] GET /graph/metadata - returning ${metadata.chunkCount} chunks`);
  return metadata;
});

// Get chunks by IDs
app.post<{
  Body: { chunkIds: string[] }
}>('/graph/chunks', async (request) => {
  const { chunkIds } = request.body;

  if (!Array.isArray(chunkIds)) {
    return { error: 'chunkIds must be an array' };
  }

  const chunks = graph.getChunks(chunkIds);
  return { chunks };
});

// Get all chunk IDs (for testing)
app.get('/graph/chunk-ids', async () => {
  return { chunkIds: graph.getAllChunkIds() };
});

const start = async () => {
  try {
    await app.listen({ port: 3001, host: '0.0.0.0' });
    console.log('Mock server running at http://localhost:3001');
  } catch (err) {
    app.log.error(err);
    process.exit(1);
  }
};

start();
