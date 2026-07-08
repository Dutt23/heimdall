/**
 * Mock tile data for development and testing
 * Provides sample tiles without requiring a backend server
 */

import { TileBlob, TileItem } from '@heimdall/api-contracts'

/**
 * Generate mock tile data
 */
export function generateMockTile(level: number, tx: number, ty: number): TileBlob {
  // Each tile contains some sample points
  // Tile position in world space
  const tileSize = Math.pow(2, 27 + level)
  const baseX = tx * tileSize
  const baseY = ty * tileSize
  
  const items: TileItem[] = []
  
  // Generate a few random points in this tile
  const pointsPerTile = 5 + Math.floor(Math.random() * 20)
  for (let i = 0; i < pointsPerTile; i++) {
    const x = baseX + Math.random() * tileSize
    const y = baseY + Math.random() * tileSize
    
    items.push({
      x,
      y,
      kind: Math.random() > 0.8 ? 'PARTITION' : 'NODE',
      id: `item_${tx}_${ty}_${i}`,
      radius: Math.random() * 10 + 5,
    })
  }
  
  return {
    level,
    tx,
    ty,
    items,
    aggEdges: [],
    truncated: false,
    asOfTs: Date.now(),
  }
}

/**
 * Generate mock tiles for a batch request
 */
export function generateMockTiles(
  level: number,
  coords: Array<{ tx: number; ty: number }>
): TileBlob[] {
  return coords.map(({ tx, ty }) => generateMockTile(level, tx, ty))
}
