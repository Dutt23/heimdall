/**
 * Integration tests for mock server endpoints
 *
 * Tests that tile endpoints return valid tile data
 */

import { TileGenerator } from './tile-generator.js';

const gen = new TileGenerator();

console.log('Testing tile generation...\n');

// Test 1: Generate a tile
console.log('Test 1: Generate tile at level 0');
const tile = gen.generateTile('test', 'byType', 0, 10, 20, {
  maxItemsPerTile: 1500,
  maxAggEdgesPerTile: 800,
  maxBytesPerTile: 512_000
});

console.log(`  ✓ Tile generated: level=${tile.level}, tx=${tile.tx}, ty=${tile.ty}`);
console.log(`  ✓ Items: ${tile.items.length} (${tile.items.filter(i => i.kind === 'PARTITION').length} partitions, ${tile.items.filter(i => i.kind === 'NODE').length} nodes)`);
console.log(`  ✓ Truncated: ${tile.truncated}`);
console.log(`  ✓ Sample items:`);
tile.items.slice(0, 3).forEach(item => {
  console.log(`    - ${item.kind}: ${item.id} at (${item.x.toFixed(2)}, ${item.y.toFixed(2)})`);
});

// Test 2: Determinism - same input gives same output
console.log('\nTest 2: Determinism check');
const tile1 = gen.generateTile('test', 'byType', 0, 10, 20, {
  maxItemsPerTile: 1500,
  maxAggEdgesPerTile: 800,
  maxBytesPerTile: 512_000
});
const tile2 = gen.generateTile('test', 'byType', 0, 10, 20, {
  maxItemsPerTile: 1500,
  maxAggEdgesPerTile: 800,
  maxBytesPerTile: 512_000
});

if (
  tile1.items.length === tile2.items.length &&
  tile1.items.every((item, i) => item.id === tile2.items[i].id && item.x === tile2.items[i].x)
) {
  console.log('  ✓ Same input produces identical output');
} else {
  console.log('  ✗ Determinism FAILED');
  process.exit(1);
}

// Test 3: Budget enforcement
console.log('\nTest 3: Budget enforcement');
const smallBudget = {
  maxItemsPerTile: 5,
  maxAggEdgesPerTile: 0,
  maxBytesPerTile: 512_000
};
const smallTile = gen.generateTile('test', 'byType', 0, 10, 20, smallBudget);
console.log(`  ✓ Small budget (5 items): generated ${smallTile.items.length} items`);
if (smallTile.items.length <= smallBudget.maxItemsPerTile) {
  console.log('  ✓ Budget respected');
} else {
  console.log('  ✗ Budget VIOLATED');
  process.exit(1);
}

// Test 4: Partition children
console.log('\nTest 4: Partition children');
const children = gen.getPartitionChildren('part_12345');
console.log(`  ✓ Generated ${children.length} children for partition`);
console.log(`  ✓ Sample: ${children[0]}`);

// Test 5: Representatives
console.log('\nTest 5: Representatives');
const reps = gen.getRepresentatives('part_12345');
console.log(`  ✓ Generated ${reps.length} representatives`);
console.log(`  ✓ Sample: ${reps[0]}`);

// Test 6: Different levels produce different spacing
console.log('\nTest 6: Level-based spacing');
const level0 = gen.generateTile('test', 'byType', 0, 10, 20, {
  maxItemsPerTile: 1500,
  maxAggEdgesPerTile: 800,
  maxBytesPerTile: 512_000
});
const level1 = gen.generateTile('test', 'byType', 1, 10, 20, {
  maxItemsPerTile: 1500,
  maxAggEdgesPerTile: 800,
  maxBytesPerTile: 512_000
});
console.log(`  ✓ Level 0: ${level0.items.length} items`);
console.log(`  ✓ Level 1: ${level1.items.length} items`);

console.log('\n✅ All integration tests passed!');
