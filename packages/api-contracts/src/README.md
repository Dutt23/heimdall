# API Contracts

This package defines the TypeScript interfaces and types that form the contract between different parts of the Heimdall system:

- **Mock Server** → **UI Application**: Graph metadata and chunk data
- **WASM Module** → **UI Renderer**: Viewport query results

## Package Structure

```
src/
├── types/
│   ├── graph.ts          # Core graph and chunk types
│   └── CLAUDE.md
├── examples/
│   ├── chunk-metadata-usage.ts  # Usage examples for all types
│   └── CLAUDE.md
├── index.ts              # Main export file
└── README.md            # This file
```

## Core Types

### Graph Structure Types

- **ChunkBounds**: Spatial bounds of a chunk (minX, maxX, minY, maxY)
- **ChunkMetadata**: Metadata for a single chunk (id, type, bounds, counts, version info)
- **GraphMetadata**: Complete graph structure (chunks, totals, versions)

### Rendering Types

- **Viewport**: Camera view (x, y, width, height)
- **LOD**: Level of Detail (`'heatmap' | 'clusters' | 'nodes' | 'detail'`)
- **ViewportQueryResult**: Query results from WASM module

## Quick Start

Import types from the package:

```typescript
import {
  ChunkMetadata,
  GraphMetadata,
  ViewportQueryResult,
  LOD,
  Viewport,
  ChunkBounds
} from '@heimdall/api-contracts'

// Use in your code
const metadata: GraphMetadata = { ... }
const result: ViewportQueryResult = { ... }
```

## System Integration

### Mock Server Usage

```typescript
// Provide graph structure
const graphMetadata: GraphMetadata = {
  chunkCount: 16,
  chunks: [ ... ],
  totalNodes: 4096,
  totalEdges: 8192,
  schemaVersion: 1,
  graphVersion: 'v1.0'
}

// Return from /api/graph/metadata endpoint
response.json(graphMetadata)
```

### WASM Module Usage

```typescript
// Input: Viewport and chunks
const viewport: Viewport = { x: 0, y: 0, width: 800, height: 600 }
const chunks: ChunkMetadata[] = [ ... ]

// Process in WASM
const result = wasmModule.queryViewport(viewport, chunks)

// Result: chunks to render and LOD level
const result: ViewportQueryResult = {
  chunkIds: ['node:c0', 'edge:c0:c1'],
  lod: 'nodes',
  totalNodes: 256,
  totalEdges: 512,
  incomplete: false,
  queryTimeMs: 2.5
}
```

### UI Renderer Usage

```typescript
// Receive metadata on load
const graphMetadata = await fetch('/api/graph/metadata')

// Query WASM on viewport change
const queryResult = wasmModule.queryViewport(viewport, graphMetadata.chunks)

// Render based on LOD
switch (queryResult.lod) {
  case 'heatmap':
    renderHeatmap(queryResult.chunkIds)
    break
  case 'clusters':
    renderClusters(queryResult.chunkIds)
    break
  case 'nodes':
    renderNodes(queryResult.chunkIds)
    break
}
```

## Chunk ID Format

Chunk IDs follow a naming convention:

- **Node chunks**: `"node:c{index}"`
  - Example: `"node:c0"`, `"node:c15"`
  - Represents a spatial grid of nodes

- **Edge chunks**: `"edge:c{row}:c{col}"`
  - Example: `"edge:c0:c1"`, `"edge:c1:c0"`
  - Represents edges between specific node chunk pairs

## Version Fields

Both `ChunkMetadata` and `GraphMetadata` include version fields:

- **schemaVersion**: Incremented when the binary format of chunks changes
  - Used to detect incompatibility between WASM module and data format
  - Update when changing chunk encoding

- **graphVersion**: Updated when the graph data changes
  - Can be a version string, git SHA, or timestamp
  - Used to invalidate caches when graph is reloaded

## Level of Detail (LOD) Strategy

The WASM module determines the appropriate rendering level based on chunk count:

| Chunk Count | LOD | Use Case |
|---|---|---|
| > 100 | `heatmap` | Massive graphs, heat map shows density |
| 20-100 | `clusters` | Large graphs, aggregated clusters shown |
| < 20 | `nodes` | Small graphs, individual nodes rendered |
| Any (special) | `detail` | Debugging, all nodes and edges |

## Testing

See `src/examples/chunk-metadata-usage.ts` for comprehensive examples of:
- Creating valid chunk metadata
- Building graph structures
- Processing viewport queries
- Spatial intersection testing

## Build

```bash
# Build TypeScript
pnpm run build

# Generated types available in dist/
```

## Related Packages

- `@heimdall/mock-server`: Provides GraphMetadata and chunk data
- `@heimdall/viewport-wasm`: Processes ViewportQueryResult
- `@heimdall/ui-app`: Uses all these types for rendering

## Further Reading

- See `TYPES_DOCUMENTATION.md` for detailed type documentation
- See `src/examples/chunk-metadata-usage.ts` for usage examples
