/**
 * Node Styling Configuration
 *
 * Styling Layer: This file contains visual styling decisions only.
 * It should not contain interaction logic or rendering implementation.
 *
 * Architecture: See feature/style-guidance.md for layer separation principles.
 */

export type NodeColor = [number, number, number, number] // RGBA

/**
 * Default color scheme for node types.
 *
 * These are barebones defaults. A UI designer can modify these
 * without touching interaction or rendering logic.
 */
export const DEFAULT_NODE_COLORS: Record<string, NodeColor> = {
  user: [0.2, 0.6, 1.0, 1],      // Blue
  document: [0.2, 1.0, 0.4, 1],  // Green
  folder: [1.0, 0.7, 0.2, 1]     // Orange
}

/**
 * Fallback color for unknown node types
 */
export const DEFAULT_FALLBACK_COLOR: NodeColor = [1, 1, 1, 1] // White

/**
 * Get color for a node type
 */
export function getNodeColor(type: string): NodeColor {
  return DEFAULT_NODE_COLORS[type] || DEFAULT_FALLBACK_COLOR
}
