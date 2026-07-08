use std::collections::HashMap;

/// Enumeration of item types in the spatial index
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemKind {
    Partition = 0,
    Node = 1,
}

/// Efficient spatial index for loaded items (partitions and nodes) with cache-friendly iteration
///
/// Uses packed arrays for spatial data and a dynamic grid for fast range queries.
/// Supports insertion, update, removal, rectangular queries, and hit testing.
pub struct LoadedItemsIndex {
    // Packed arrays for cache-friendly iteration
    ids: Vec<u64>,
    x_coords: Vec<f32>,
    y_coords: Vec<f32>,
    radii: Vec<f32>,
    kinds: Vec<ItemKind>,

    // Dynamic spatial grid: (cell_x, cell_y) -> indices in the arrays above
    grid: HashMap<(i32, i32), Vec<usize>>,

    // Spatial grid cell size (world units)
    grid_cell_size: f32,

    // Quick lookup: id -> index in arrays
    id_to_index: HashMap<u64, usize>,
}

impl LoadedItemsIndex {
    /// Create a new empty spatial index
    ///
    /// # Arguments
    /// * `grid_cell_size` - Size of each grid cell in world units
    pub fn new(grid_cell_size: f32) -> Self {
        LoadedItemsIndex {
            ids: Vec::new(),
            x_coords: Vec::new(),
            y_coords: Vec::new(),
            radii: Vec::new(),
            kinds: Vec::new(),
            grid: HashMap::new(),
            grid_cell_size,
            id_to_index: HashMap::new(),
        }
    }

    /// Insert an item into the spatial index
    ///
    /// # Arguments
    /// * `id` - Unique item identifier
    /// * `x`, `y` - Position in world coordinates
    /// * `radius` - Collision radius for the item
    /// * `kind` - Type of item (Partition or Node)
    ///
    /// # Returns
    /// `true` if insertion succeeded, `false` if item already exists
    pub fn insert(&mut self, id: u64, x: f32, y: f32, radius: f32, kind: ItemKind) -> bool {
        if self.id_to_index.contains_key(&id) {
            return false; // Item already exists
        }

        let index = self.ids.len();
        self.ids.push(id);
        self.x_coords.push(x);
        self.y_coords.push(y);
        self.radii.push(radius);
        self.kinds.push(kind);
        self.id_to_index.insert(id, index);

        // Add to grid
        let cell_x = (x / self.grid_cell_size).floor() as i32;
        let cell_y = (y / self.grid_cell_size).floor() as i32;
        self.grid
            .entry((cell_x, cell_y))
            .or_insert_with(Vec::new)
            .push(index);

        true
    }

    /// Update an item's position
    ///
    /// # Arguments
    /// * `id` - Item identifier
    /// * `x`, `y` - New position
    ///
    /// # Returns
    /// `true` if update succeeded, `false` if item not found
    pub fn update(&mut self, id: u64, x: f32, y: f32) -> bool {
        if let Some(&index) = self.id_to_index.get(&id) {
            let old_x = self.x_coords[index];
            let old_y = self.y_coords[index];
            let radius = self.radii[index];

            // If position changed, update grid
            if (old_x - x).abs() > f32::EPSILON || (old_y - y).abs() > f32::EPSILON {
                // Remove from old grid cell
                let old_cell_x = (old_x / self.grid_cell_size).floor() as i32;
                let old_cell_y = (old_y / self.grid_cell_size).floor() as i32;
                if let Some(cell) = self.grid.get_mut(&(old_cell_x, old_cell_y)) {
                    cell.retain(|&idx| idx != index);
                }

                // Add to new grid cell
                let new_cell_x = (x / self.grid_cell_size).floor() as i32;
                let new_cell_y = (y / self.grid_cell_size).floor() as i32;
                self.grid
                    .entry((new_cell_x, new_cell_y))
                    .or_insert_with(Vec::new)
                    .push(index);
            }

            self.x_coords[index] = x;
            self.y_coords[index] = y;
            true
        } else {
            false
        }
    }

    /// Remove an item from the spatial index
    ///
    /// # Arguments
    /// * `id` - Item identifier
    ///
    /// # Returns
    /// `true` if removal succeeded, `false` if item not found
    pub fn remove(&mut self, id: u64) -> bool {
        if let Some(index) = self.id_to_index.remove(&id) {
            let x = self.x_coords[index];
            let y = self.y_coords[index];

            // Remove from grid
            let cell_x = (x / self.grid_cell_size).floor() as i32;
            let cell_y = (y / self.grid_cell_size).floor() as i32;
            if let Some(cell) = self.grid.get_mut(&(cell_x, cell_y)) {
                cell.retain(|&idx| idx != index);
                // Clean up empty cells
                if cell.is_empty() {
                    self.grid.remove(&(cell_x, cell_y));
                }
            }

            // Swap with last element to maintain compact array
            let last_index = self.ids.len() - 1;
            if index != last_index {
                let last_id = self.ids[last_index];
                self.ids[index] = last_id;
                self.x_coords[index] = self.x_coords[last_index];
                self.y_coords[index] = self.y_coords[last_index];
                self.radii[index] = self.radii[last_index];
                self.kinds[index] = self.kinds[last_index];
                self.id_to_index.insert(last_id, index);

                // Update grid reference for moved element
                let moved_x = self.x_coords[index];
                let moved_y = self.y_coords[index];
                let moved_cell_x = (moved_x / self.grid_cell_size).floor() as i32;
                let moved_cell_y = (moved_y / self.grid_cell_size).floor() as i32;
                if let Some(cell) = self.grid.get_mut(&(moved_cell_x, moved_cell_y)) {
                    if let Some(pos) = cell.iter().position(|&idx| idx == last_index) {
                        cell[pos] = index;
                    }
                }
            }

            // Remove last element
            self.ids.pop();
            self.x_coords.pop();
            self.y_coords.pop();
            self.radii.pop();
            self.kinds.pop();

            true
        } else {
            false
        }
    }

    /// Query items in a rectangular region
    ///
    /// # Arguments
    /// * `min_x`, `max_x` - X bounds
    /// * `min_y`, `max_y` - Y bounds
    ///
    /// # Returns
    /// Vector of IDs of items in the region
    pub fn query_rect(&self, min_x: f32, max_x: f32, min_y: f32, max_y: f32) -> Vec<u64> {
        let mut result = Vec::new();

        let min_cell_x = (min_x / self.grid_cell_size).floor() as i32;
        let max_cell_x = (max_x / self.grid_cell_size).floor() as i32;
        let min_cell_y = (min_y / self.grid_cell_size).floor() as i32;
        let max_cell_y = (max_y / self.grid_cell_size).floor() as i32;

        for cell_x in min_cell_x..=max_cell_x {
            for cell_y in min_cell_y..=max_cell_y {
                if let Some(indices) = self.grid.get(&(cell_x, cell_y)) {
                    for &idx in indices {
                        // Skip if index is out of bounds (stale grid reference)
                        if idx >= self.ids.len() {
                            continue;
                        }

                        let x = self.x_coords[idx];
                        let y = self.y_coords[idx];

                        if x >= min_x && x <= max_x && y >= min_y && y <= max_y {
                            result.push(self.ids[idx]);
                        }
                    }
                }
            }
        }

        result
    }

    /// Hit test for a point within a radius
    ///
    /// # Arguments
    /// * `x`, `y` - Point position
    /// * `radius` - Search radius
    ///
    /// # Returns
    /// ID of closest item within radius, or None if no items found
    pub fn hit_test(&self, x: f32, y: f32, radius: f32) -> Option<u64> {
        let mut closest: Option<(f32, u64)> = None;
        let search_min_x = x - radius;
        let search_max_x = x + radius;
        let search_min_y = y - radius;
        let search_max_y = y + radius;

        let min_cell_x = (search_min_x / self.grid_cell_size).floor() as i32;
        let max_cell_x = (search_max_x / self.grid_cell_size).floor() as i32;
        let min_cell_y = (search_min_y / self.grid_cell_size).floor() as i32;
        let max_cell_y = (search_max_y / self.grid_cell_size).floor() as i32;

        for cell_x in min_cell_x..=max_cell_x {
            for cell_y in min_cell_y..=max_cell_y {
                if let Some(indices) = self.grid.get(&(cell_x, cell_y)) {
                    for &idx in indices {
                        // Skip if index is out of bounds (stale grid reference)
                        if idx >= self.ids.len() {
                            continue;
                        }

                        let ix = self.x_coords[idx];
                        let iy = self.y_coords[idx];
                        let ir = self.radii[idx];
                        let dist = ((ix - x) * (ix - x) + (iy - y) * (iy - y)).sqrt();

                        if dist <= radius + ir {
                            if let Some((best_dist, _)) = closest {
                                if dist < best_dist {
                                    closest = Some((dist, self.ids[idx]));
                                }
                            } else {
                                closest = Some((dist, self.ids[idx]));
                            }
                        }
                    }
                }
            }
        }

        closest.map(|(_, id)| id)
    }

    /// Get item details by ID
    ///
    /// # Returns
    /// Tuple of (x, y, radius, kind) if found, None otherwise
    pub fn get(&self, id: u64) -> Option<(f32, f32, f32, ItemKind)> {
        self.id_to_index.get(&id).map(|&index| {
            (
                self.x_coords[index],
                self.y_coords[index],
                self.radii[index],
                self.kinds[index],
            )
        })
    }

    /// Return number of items in the index
    pub fn len(&self) -> usize {
        self.ids.len()
    }

    /// Check if index is empty
    pub fn is_empty(&self) -> bool {
        self.ids.is_empty()
    }

    /// Clear all items from the index
    pub fn clear(&mut self) {
        self.ids.clear();
        self.x_coords.clear();
        self.y_coords.clear();
        self.radii.clear();
        self.kinds.clear();
        self.grid.clear();
        self.id_to_index.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_insert_and_get() {
        let mut index = LoadedItemsIndex::new(100.0);
        assert!(index.insert(1, 50.0, 50.0, 10.0, ItemKind::Node));
        assert!(!index.insert(1, 60.0, 60.0, 10.0, ItemKind::Node)); // Duplicate

        let result = index.get(1);
        assert_eq!(result, Some((50.0, 50.0, 10.0, ItemKind::Node)));
    }

    #[test]
    fn test_update() {
        let mut index = LoadedItemsIndex::new(100.0);
        index.insert(1, 50.0, 50.0, 10.0, ItemKind::Node);

        assert!(index.update(1, 100.0, 100.0));
        assert!(!index.update(999, 0.0, 0.0)); // Non-existent

        let result = index.get(1);
        assert_eq!(result, Some((100.0, 100.0, 10.0, ItemKind::Node)));
    }

    #[test]
    fn test_remove() {
        let mut index = LoadedItemsIndex::new(100.0);
        index.insert(1, 50.0, 50.0, 10.0, ItemKind::Node);
        index.insert(2, 60.0, 60.0, 5.0, ItemKind::Partition);

        assert_eq!(index.len(), 2);
        assert!(index.remove(1));
        assert!(!index.remove(1)); // Already removed
        assert_eq!(index.len(), 1);
        assert!(index.get(1).is_none());
        assert_eq!(index.get(2), Some((60.0, 60.0, 5.0, ItemKind::Partition)));
    }

    #[test]
    fn test_query_rect() {
        let mut index = LoadedItemsIndex::new(100.0);
        index.insert(1, 50.0, 50.0, 10.0, ItemKind::Node);
        index.insert(2, 150.0, 150.0, 5.0, ItemKind::Node);
        index.insert(3, 200.0, 200.0, 8.0, ItemKind::Partition);

        let result = index.query_rect(0.0, 100.0, 0.0, 100.0);
        assert_eq!(result.len(), 1);
        assert!(result.contains(&1));

        let result = index.query_rect(0.0, 300.0, 0.0, 300.0);
        assert_eq!(result.len(), 3);
    }

    #[test]
    fn test_hit_test() {
        let mut index = LoadedItemsIndex::new(100.0);
        index.insert(1, 50.0, 50.0, 10.0, ItemKind::Node);
        index.insert(2, 100.0, 100.0, 5.0, ItemKind::Partition);

        let result = index.hit_test(55.0, 55.0, 10.0);
        assert_eq!(result, Some(1));

        let result = index.hit_test(100.0, 100.0, 50.0);
        assert!(result.is_some()); // Both items in range

        index.update(1, 0.0, 0.0);

        // Item 1 is now at (0,0), item 2 is at (100,100)
        // Searching at (500.0, 500.0) with radius 10 should find nothing
        let result = index.hit_test(500.0, 500.0, 10.0);
        assert!(result.is_none());
    }

    #[test]
    fn test_clear_removes_all() {
        let mut index = LoadedItemsIndex::new(100.0);
        index.insert(1, 50.0, 50.0, 10.0, ItemKind::Node);
        index.insert(2, 100.0, 100.0, 5.0, ItemKind::Partition);

        assert_eq!(index.len(), 2);
        index.clear();
        assert_eq!(index.len(), 0);
        assert!(index.is_empty());
        assert!(index.get(1).is_none());
        assert!(index.get(2).is_none());
    }

    // --- Edge cases ---

    #[test]
    fn test_empty_index_query_returns_empty() {
        let index = LoadedItemsIndex::new(100.0);
        let result = index.query_rect(-1000.0, 1000.0, -1000.0, 1000.0);
        assert!(result.is_empty());
    }

    #[test]
    fn test_empty_index_hit_test_returns_none() {
        let index = LoadedItemsIndex::new(100.0);
        assert!(index.hit_test(0.0, 0.0, 1000.0).is_none());
    }

    #[test]
    fn test_empty_index_is_empty() {
        let index = LoadedItemsIndex::new(100.0);
        assert!(index.is_empty());
        assert_eq!(index.len(), 0);
    }

    #[test]
    fn test_query_rect_empty_region() {
        let mut index = LoadedItemsIndex::new(100.0);
        index.insert(1, 50.0, 50.0, 10.0, ItemKind::Node);
        // Query a region with no items
        let result = index.query_rect(200.0, 300.0, 200.0, 300.0);
        assert!(result.is_empty());
    }

    #[test]
    fn test_query_rect_boundary_items() {
        let mut index = LoadedItemsIndex::new(100.0);
        // Insert item exactly on the query boundary
        index.insert(1, 0.0, 0.0, 5.0, ItemKind::Node);
        index.insert(2, 100.0, 100.0, 5.0, ItemKind::Node);

        let result = index.query_rect(0.0, 100.0, 0.0, 100.0);
        assert_eq!(result.len(), 2);
        assert!(result.contains(&1));
        assert!(result.contains(&2));
    }

    #[test]
    fn test_query_rect_viewport_larger_than_data() {
        let mut index = LoadedItemsIndex::new(100.0);
        index.insert(1, 50.0, 50.0, 5.0, ItemKind::Node);
        index.insert(2, 75.0, 75.0, 5.0, ItemKind::Partition);

        // Viewport much larger than data bounds
        let result = index.query_rect(-10000.0, 10000.0, -10000.0, 10000.0);
        assert_eq!(result.len(), 2);
        assert!(result.contains(&1));
        assert!(result.contains(&2));
    }

    // --- Bulk insert and query ---

    #[test]
    fn test_bulk_insert_1000_items() {
        let mut index = LoadedItemsIndex::new(256.0);
        for i in 0u64..1000 {
            let x = (i % 100) as f32 * 10.0;
            let y = (i / 100) as f32 * 10.0;
            assert!(index.insert(i, x, y, 5.0, ItemKind::Node));
        }
        assert_eq!(index.len(), 1000);
    }

    #[test]
    fn test_bulk_query_performance() {
        let mut index = LoadedItemsIndex::new(256.0);
        for i in 0u64..1000 {
            let x = (i % 100) as f32 * 10.0;
            let y = (i / 100) as f32 * 10.0;
            index.insert(i, x, y, 5.0, ItemKind::Node);
        }
        // Items span 0..990 x 0..90; query viewport covering all
        let result = index.query_rect(0.0, 1000.0, 0.0, 100.0);
        assert_eq!(result.len(), 1000);
    }

    #[test]
    fn test_query_rect_no_duplicates() {
        let mut index = LoadedItemsIndex::new(100.0);
        // Item exactly on cell boundary - should appear only once
        index.insert(1, 100.0, 100.0, 5.0, ItemKind::Node);
        let result = index.query_rect(0.0, 200.0, 0.0, 200.0);
        assert_eq!(result.len(), 1);
    }

    // --- Remove and swap correctness ---

    #[test]
    fn test_remove_first_of_many() {
        let mut index = LoadedItemsIndex::new(100.0);
        for i in 1u64..=5 {
            index.insert(i, i as f32 * 10.0, 0.0, 5.0, ItemKind::Node);
        }
        assert!(index.remove(1));
        assert_eq!(index.len(), 4);
        assert!(index.get(1).is_none());
        // Remaining items still accessible
        for i in 2u64..=5 {
            assert!(index.get(i).is_some());
        }
    }

    #[test]
    fn test_remove_last_item() {
        let mut index = LoadedItemsIndex::new(100.0);
        index.insert(1, 10.0, 10.0, 5.0, ItemKind::Node);
        index.insert(2, 20.0, 20.0, 5.0, ItemKind::Node);
        assert!(index.remove(2));
        assert_eq!(index.len(), 1);
        assert!(index.get(2).is_none());
        assert!(index.get(1).is_some());
    }

    #[test]
    fn test_remove_all_items() {
        let mut index = LoadedItemsIndex::new(100.0);
        for i in 1u64..=5 {
            index.insert(i, i as f32 * 10.0, 0.0, 5.0, ItemKind::Node);
        }
        for i in 1u64..=5 {
            assert!(index.remove(i));
        }
        assert!(index.is_empty());
        let result = index.query_rect(-1000.0, 1000.0, -1000.0, 1000.0);
        assert!(result.is_empty());
    }

    #[test]
    fn test_remove_nonexistent_returns_false() {
        let mut index = LoadedItemsIndex::new(100.0);
        assert!(!index.remove(999));
    }

    #[test]
    fn test_query_after_remove_no_stale_refs() {
        let mut index = LoadedItemsIndex::new(100.0);
        index.insert(1, 50.0, 50.0, 5.0, ItemKind::Node);
        index.insert(2, 60.0, 60.0, 5.0, ItemKind::Node);
        index.remove(1);
        // Query should not return removed item
        let result = index.query_rect(0.0, 200.0, 0.0, 200.0);
        assert!(!result.contains(&1));
        assert!(result.contains(&2));
    }

    // --- Update and grid movement ---

    #[test]
    fn test_update_moves_item_between_grid_cells() {
        let mut index = LoadedItemsIndex::new(100.0);
        index.insert(1, 50.0, 50.0, 5.0, ItemKind::Node);

        // Move to a completely different grid cell
        assert!(index.update(1, 500.0, 500.0));

        // Old region should not find item
        let old_region = index.query_rect(0.0, 100.0, 0.0, 100.0);
        assert!(!old_region.contains(&1));

        // New region should find item
        let new_region = index.query_rect(400.0, 600.0, 400.0, 600.0);
        assert!(new_region.contains(&1));
    }

    #[test]
    fn test_update_same_position_no_op() {
        let mut index = LoadedItemsIndex::new(100.0);
        index.insert(1, 50.0, 50.0, 5.0, ItemKind::Node);
        assert!(index.update(1, 50.0, 50.0));
        assert_eq!(index.get(1), Some((50.0, 50.0, 5.0, ItemKind::Node)));
    }

    #[test]
    fn test_update_nonexistent_returns_false() {
        let mut index = LoadedItemsIndex::new(100.0);
        assert!(!index.update(42, 0.0, 0.0));
    }

    // --- Hit test precision ---

    #[test]
    fn test_hit_test_exact_center() {
        let mut index = LoadedItemsIndex::new(100.0);
        index.insert(1, 50.0, 50.0, 10.0, ItemKind::Node);
        // Hit test exactly at item center with tiny radius
        let result = index.hit_test(50.0, 50.0, 1.0);
        assert_eq!(result, Some(1));
    }

    #[test]
    fn test_hit_test_outside_radius() {
        let mut index = LoadedItemsIndex::new(100.0);
        index.insert(1, 50.0, 50.0, 5.0, ItemKind::Node);
        // Test point far enough away that item radius doesn't bridge the gap
        // Distance = sqrt((200-50)^2 + (200-50)^2) = ~212, radius=5, search=1 => 1+5=6 < 212
        let result = index.hit_test(200.0, 200.0, 1.0);
        assert!(result.is_none());
    }

    #[test]
    fn test_hit_test_picks_closest() {
        let mut index = LoadedItemsIndex::new(100.0);
        index.insert(1, 50.0, 50.0, 5.0, ItemKind::Node);
        index.insert(2, 60.0, 60.0, 5.0, ItemKind::Partition);

        // Both items in range, item 2 is closer to (62, 62)
        let result = index.hit_test(62.0, 62.0, 20.0);
        assert_eq!(result, Some(2));
    }

    // --- ItemKind variants ---

    #[test]
    fn test_insert_both_kinds() {
        let mut index = LoadedItemsIndex::new(100.0);
        assert!(index.insert(1, 10.0, 10.0, 5.0, ItemKind::Node));
        assert!(index.insert(2, 20.0, 20.0, 5.0, ItemKind::Partition));

        assert_eq!(index.get(1).unwrap().3, ItemKind::Node);
        assert_eq!(index.get(2).unwrap().3, ItemKind::Partition);
    }

    // --- ID boundary values ---

    #[test]
    fn test_large_id_values() {
        let mut index = LoadedItemsIndex::new(100.0);
        let max_id = u64::MAX;
        assert!(index.insert(max_id, 50.0, 50.0, 5.0, ItemKind::Node));
        assert_eq!(index.get(max_id).unwrap().3, ItemKind::Node);
        assert!(index.remove(max_id));
        assert!(index.get(max_id).is_none());
    }

    #[test]
    fn test_id_zero() {
        let mut index = LoadedItemsIndex::new(100.0);
        assert!(index.insert(0, 10.0, 10.0, 3.0, ItemKind::Partition));
        let result = index.query_rect(0.0, 50.0, 0.0, 50.0);
        assert!(result.contains(&0));
    }

    // --- Negative coordinates ---

    #[test]
    fn test_negative_coordinates() {
        let mut index = LoadedItemsIndex::new(100.0);
        index.insert(1, -50.0, -50.0, 5.0, ItemKind::Node);
        index.insert(2, -150.0, -150.0, 5.0, ItemKind::Node);

        let result = index.query_rect(-200.0, 0.0, -200.0, 0.0);
        assert_eq!(result.len(), 2);

        // Should not appear in positive region
        let positive = index.query_rect(0.0, 100.0, 0.0, 100.0);
        assert!(positive.is_empty());
    }

    #[test]
    fn test_mixed_positive_negative_coordinates() {
        let mut index = LoadedItemsIndex::new(100.0);
        index.insert(1, -50.0, 50.0, 5.0, ItemKind::Node);
        index.insert(2, 50.0, -50.0, 5.0, ItemKind::Partition);
        index.insert(3, 50.0, 50.0, 5.0, ItemKind::Node);
        index.insert(4, -50.0, -50.0, 5.0, ItemKind::Partition);

        let all = index.query_rect(-100.0, 100.0, -100.0, 100.0);
        assert_eq!(all.len(), 4);
    }

    // --- Grid cell size effects ---

    #[test]
    fn test_small_grid_cell_size() {
        let mut index = LoadedItemsIndex::new(1.0);
        index.insert(1, 0.5, 0.5, 0.1, ItemKind::Node);
        index.insert(2, 1.5, 1.5, 0.1, ItemKind::Node);

        let result = index.query_rect(0.0, 2.0, 0.0, 2.0);
        assert_eq!(result.len(), 2);
    }

    #[test]
    fn test_large_grid_cell_size() {
        let mut index = LoadedItemsIndex::new(10000.0);
        index.insert(1, 100.0, 100.0, 5.0, ItemKind::Node);
        index.insert(2, 9000.0, 9000.0, 5.0, ItemKind::Node);

        // Both in the same grid cell
        let result = index.query_rect(0.0, 10000.0, 0.0, 10000.0);
        assert_eq!(result.len(), 2);
    }
}
