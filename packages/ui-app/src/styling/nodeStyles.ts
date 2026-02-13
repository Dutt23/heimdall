import { Tag } from '@heimdall/api-contracts'

/**
 * Node color in RGBA format (normalized to 0.0-1.0 range)
 */
export type NodeColor = [number, number, number, number]

/**
 * Default colors for node types/kinds
 * PARTITION bubbles use a distinct blue color
 * NODE representatives use type-based colors
 */
export const DEFAULT_NODE_COLORS: Record<string, NodeColor> = {
  PARTITION: [100 / 255, 150 / 255, 255 / 255, 1], // Light blue for partitions
  default: [1, 1, 1, 1] // White fallback
}

/**
 * Tag key colors for visual distinction
 */
const TAG_KEY_COLORS: Record<string, NodeColor> = {
  company: [59 / 255, 130 / 255, 246 / 255, 1], // Blue (#3b82f6)
  priority: [239 / 255, 68 / 255, 68 / 255, 1], // Red (#ef4444)
  type: [16 / 255, 185 / 255, 129 / 255, 1], // Green (#10b981)
  status: [245 / 255, 158 / 255, 11 / 255, 1], // Amber (#f59e0b)
  department: [168 / 255, 85 / 255, 247 / 255, 1], // Purple (#a855f7)
  team: [236 / 255, 72 / 255, 153 / 255, 1], // Pink (#ec4899)
  environment: [14 / 255, 165 / 255, 233 / 255, 1] // Sky blue (#0ea5e9)
}

/**
 * Get color for a node based on its kind
 */
export function getNodeColor(kind: string): NodeColor {
  return DEFAULT_NODE_COLORS[kind] || DEFAULT_NODE_COLORS['default']
}

/**
 * Get color for a tag key
 * Hash-based for consistency
 */
export function getTagKeyColor(key: string): NodeColor {
  if (key in TAG_KEY_COLORS) {
    return TAG_KEY_COLORS[key]
  }

  // Hash-based color for unknown keys
  let hash = 0
  for (let i = 0; i < key.length; i++) {
    hash = ((hash << 5) - hash) + key.charCodeAt(i)
    hash = hash & hash // Convert to 32bit integer
  }

  const hue = Math.abs(hash) % 360
  const sat = 60 + (Math.abs(hash) % 20) // 60-80%
  const light = 55 + (Math.abs(hash) % 15) // 55-70%

  return hslToRgba(hue, sat, light)
}

/**
 * Get color for a specific tag
 */
export function getTagColor(tag: Tag): NodeColor {
  return getTagKeyColor(tag.key)
}

/**
 * Convert HSL to RGBA (normalized to 0.0-1.0)
 */
function hslToRgba(h: number, s: number, l: number): NodeColor {
  h = h % 360
  s = s / 100
  l = l / 100

  const c = (1 - Math.abs(2 * l - 1)) * s
  const hp = h / 60
  const x = c * (1 - Math.abs((hp % 2) - 1))

  let r = 0,
    g = 0,
    b = 0

  if (hp < 1) [r, g, b] = [c, x, 0]
  else if (hp < 2) [r, g, b] = [x, c, 0]
  else if (hp < 3) [r, g, b] = [0, c, x]
  else if (hp < 4) [r, g, b] = [0, x, c]
  else if (hp < 5) [r, g, b] = [x, 0, c]
  else [r, g, b] = [c, 0, x]

  const m = l - c / 2

  return [r + m, g + m, b + m, 1] as NodeColor
}

/**
 * Blend two colors together (linear interpolation)
 * @param color1 First color
 * @param color2 Second color
 * @param factor Blend factor (0.0 = color1, 1.0 = color2)
 */
export function blendColors(
  color1: NodeColor,
  color2: NodeColor,
  factor: number
): NodeColor {
  const f = Math.min(Math.max(factor, 0), 1)
  return [
    color1[0] * (1 - f) + color2[0] * f,
    color1[1] * (1 - f) + color2[1] * f,
    color1[2] * (1 - f) + color2[2] * f,
    color1[3] * (1 - f) + color2[3] * f
  ]
}

/**
 * Get color priority for a node
 * Selection yellow > Tag color > Kind color
 */
export function getNodeColorByPriority(
  kind: string,
  tags: Tag[] | undefined,
  isSelected: boolean
): NodeColor {
  // Selection always wins
  if (isSelected) {
    return [1, 1, 0, 1] // Yellow
  }

  // Use tag color if available
  if (tags && tags.length > 0) {
    // Use the first tag's color
    return getTagColor(tags[0])
  }

  // Fall back to kind color
  return getNodeColor(kind)
}
