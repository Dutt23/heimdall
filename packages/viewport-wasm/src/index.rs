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
    /// Create a new LoadedItemsIndex with the given grid cell size
    ///
    /// # Arguments
    /// * `grid_cell_size` - The size of each grid cell in world units
    ///
    /// # Example
    /// ```
    /// let index = LoadedItemsIndex::new(100.0);
    /// assert_eq!(index.len(), 0);
    /// ```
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

    /// Insert an item into the index
    ///
    /// # Arguments
    /// * `id` - Unique identifier for the item
    /// * `x` - X coordinate in world space
    /// * `y` - Y coordinate in world space
    /// * `radius` - Radius of the item
    /// * `kind` - Type of item (Partition or Node)
    ///
    /// # Panics
    /// Panics if an item with the same ID already exists
    pub fn insert(&mut self, id: u64, x: f32, y: f32, radius: f32, kind: ItemKind) {
        if self.id_to_index.contains_key(&id) {
            panic!("Item with id {} already exists", id);
        }

        let index = self.ids.len();

        // Add to packed arrays
        self.ids.push(id);
        self.x_coords.push(x);
        self.y_coords.push(y);
        self.radii.push(radius);
        self.kinds.push(kind);

        // Add to id lookup
        self.id_to_index.insert(id, index);

        // Add to spatial grid
        let (cell_x, cell_y) = self.world_to_cell(x, y);
        self.grid
            .entry((cell_x, cell_y))
            .or_insert_with(Vec::new)
            .push(index);
    }

    /// Update an item's position
    ///
    /// # Arguments
    /// * `id` - The ID of the item to update
    /// * `x` - New X coordinate
    /// * `y` - New Y coordinate
    ///
    /// # Returns
    /// `true` if the item was found and updated, `false` otherwise
    pub fn update(&mut self, id: u64, x: f32, y: f32) -> bool {
        let Some(&index) = self.id_to_index.get(&id) else {
            return false;
        };

        let old_x = self.x_coords[index];
        let old_y = self.y_coords[index];

        // If position hasn't changed, no need to update grid
        if (old_x - x).abs() < f32::EPSILON && (old_y - y).abs() < f32::EPSILON {
            return true;
        }

        let old_cell = self.world_to_cell(old_x, old_y);
        let new_cell = self.world_to_cell(x, y);

        // Only update grid if cell changed
        if old_cell != new_cell {
            // Remove from old cell
            if let Some(cell_indices) = self.grid.get_mut(&old_cell) {
                cell_indices.retain(|&i| i != index);
                if cell_indices.is_empty() {
                    self.grid.remove(&old_cell);
                }
            }

            // Add to new cell
            self.grid
                .entry(new_cell)
                .or_insert_with(Vec::new)
                .push(index);
        }

        // Update coordinates
        self.x_coords[index] = x;
        self.y_coords[index] = y;

        true
    }

    /// Remove an item from the index
    ///
    /// # Arguments
    /// * `id` - The ID of the item to remove
    ///
    /// # Returns
    /// `true` if the item was found and removed, `false` otherwise
    pub fn remove(&mut self, id: u64) -> bool {
        let Some(&index) = self.id_to_index.get(&id) else {
            return false;
        };

        let last_index = self.ids.len() - 1;

        // Get the grid cell of the item being removed BEFORE modifying arrays
        let (remove_cell_x, remove_cell_y) = self.world_to_cell(
            self.x_coords[index],
            self.y_coords[index],
        );

        if index != last_index {
            // Swap with last element
            let last_id = self.ids[last_index];

            self.ids[index] = last_id;
            self.x_coords[index] = self.x_coords[last_index];
            self.y_coords[index] = self.y_coords[last_index];
            self.radii[index] = self.radii[last_index];
            self.kinds[index] = self.kinds[last_index];

            // Update id_to_index for the swapped item
            self.id_to_index.insert(last_id, index);

            // Update grid for the swapped item
            let (cell_x, cell_y) = self.world_to_cell(
                self.x_coords[index],
                self.y_coords[index],
            );
            if let Some(cell_indices) = self.grid.get_mut(&(cell_x, cell_y)) {
                if let Some(pos) = cell_indices.iter().position(|&i| i == last_index) {
                    cell_indices[pos] = index;
                }
            }
        }

        // Remove the last element
        self.ids.pop();
        self.x_coords.pop();
        self.y_coords.pop();
        self.radii.pop();
        self.kinds.pop();

        // Remove from grid at the original item's location
        if let Some(cell_indices) = self.grid.get_mut(&(remove_cell_x, remove_cell_y)) {
            cell_indices.retain(|&i| i != index);
            if cell_indices.is_empty() {
                self.grid.remove(&(remove_cell_x, remove_cell_y));
            }
        }

        // Remove from id_to_index
        self.id_to_index.remove(&id);

        true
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

    /// Query for items within a rectangular region
    ///
    /// # Arguments
    /// * `min_x` - Minimum X coordinate of the query box
    /// * `max_x` - Maximum X coordinate of the query box
    /// * `min_y` - Minimum Y coordinate of the query box
    /// * `max_y` - Maximum Y coordinate of the query box
    ///
    /// # Returns
    /// Vector of item IDs that overlap with the query rectangle
    pub fn query_rect(&self, min_x: f32, max_x: f32, min_y: f32, max_y: f32) -> Vec<u64> {
        let min_cell = self.world_to_cell(min_x, min_y);
        let max_cell = self.world_to_cell(max_x, max_y);

        let mut result = Vec::new();
        let mut seen = std::collections::HashSet::new();

        // Iterate over all cells in the range
        for cell_x in min_cell.0..=max_cell.0 {
            for cell_y in min_cell.1..=max_cell.1 {
                if let Some(indices) = self.grid.get(&(cell_x, cell_y)) {
                    for &index in indices {
                        if seen.insert(index) {
                            let x = self.x_coords[index];
                            let y = self.y_coords[index];
                            let radius = self.radii[index];

                            // AABB test: circle center within or intersecting rectangle
                            if x + radius >= min_x
                                && x - radius <= max_x
                                && y + radius >= min_y
                                && y - radius <= max_y
                            {
                                result.push(self.ids[index]);
                            }
                        }
                    }
                }
            }
        }

        result
    }

    /// Hit test at a point with a radius, returning the closest item
    ///
    /// # Arguments
    /// * `x` - X coordinate
    /// * `y` - Y coordinate
    /// * `radius` - Search radius
    ///
    /// # Returns
    /// ID of the closest item within the radius, or None if no items found
    pub fn hit_test(&self, x: f32, y: f32, radius: f32) -> Option<u64> {
        let search_items = self.query_rect(x - radius, x + radius, y - radius, y + radius);

        if search_items.is_empty() {
            return None;
        }

        let mut closest_id = search_items[0];
        let mut closest_distance = f32::MAX;

        for id in search_items {
            let Some(&index) = self.id_to_index.get(&id) else {
                continue;
            };

            let dx = self.x_coords[index] - x;
            let dy = self.y_coords[index] - y;
            let distance = (dx * dx + dy * dy).sqrt();

            if distance < closest_distance {
                closest_distance = distance;
                closest_id = id;
            }
        }

        if closest_distance < radius {
            Some(closest_id)
        } else {
            None
        }
    }

    /// Get an item's properties
    ///
    /// # Arguments
    /// * `id` - The ID of the item to retrieve
    ///
    /// # Returns
    /// `Some((x, y, radius, kind))` if found, `None` otherwise
    pub fn get(&self, id: u64) -> Option<(f32, f32, f32, ItemKind)> {
        let &index = self.id_to_index.get(&id)?;
        Some((
            self.x_coords[index],
            self.y_coords[index],
            self.radii[index],
            self.kinds[index],
        ))
    }

    /// Get the number of items in the index
    pub fn len(&self) -> usize {
        self.ids.len()
    }

    /// Check if the index is empty
    pub fn is_empty(&self) -> bool {
        self.ids.is_empty()
    }

    /// Convert world coordinates to grid cell coordinates
    fn world_to_cell(&self, x: f32, y: f32) -> (i32, i32) {
        let cell_x = (x / self.grid_cell_size).floor() as i32;
        let cell_y = (y / self.grid_cell_size).floor() as i32;
        (cell_x, cell_y)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_insert_single_item() {
        let mut index = LoadedItemsIndex::new(100.0);
        index.insert(1, 50.0, 50.0, 10.0, ItemKind::Partition);

        assert_eq!(index.len(), 1);
        let (x, y, radius, kind) = index.get(1).unwrap();
        assert_eq!(x, 50.0);
        assert_eq!(y, 50.0);
        assert_eq!(radius, 10.0);
        assert_eq!(kind, ItemKind::Partition);
    }

    #[test]
    fn test_insert_multiple_items() {
        let mut index = LoadedItemsIndex::new(100.0);

        for i in 0..10 {
            let kind = if i % 2 == 0 {
                ItemKind::Partition
            } else {
                ItemKind::Node
            };
            index.insert(i as u64, (i * 20) as f32, (i * 15) as f32, 5.0, kind);
        }

        assert_eq!(index.len(), 10);

        // Verify a few items
        let (x, _y, _, kind) = index.get(0).unwrap();
        assert_eq!(x, 0.0);
        assert_eq!(kind, ItemKind::Partition);

        let (x, _y, _, kind) = index.get(1).unwrap();
        assert_eq!(x, 20.0);
        assert_eq!(kind, ItemKind::Node);
    }

    #[test]
    fn test_update_item_position() {
        let mut index = LoadedItemsIndex::new(100.0);
        index.insert(1, 50.0, 50.0, 10.0, ItemKind::Node);

        assert!(index.update(1, 150.0, 150.0));

        let (x, y, _, _) = index.get(1).unwrap();
        assert_eq!(x, 150.0);
        assert_eq!(y, 150.0);
    }

    #[test]
    fn test_update_nonexistent_item() {
        let mut index = LoadedItemsIndex::new(100.0);
        index.insert(1, 50.0, 50.0, 10.0, ItemKind::Node);

        assert!(!index.update(999, 150.0, 150.0));
    }

    #[test]
    fn test_remove_item() {
        let mut index = LoadedItemsIndex::new(100.0);
        index.insert(1, 50.0, 50.0, 10.0, ItemKind::Node);
        index.insert(2, 100.0, 100.0, 5.0, ItemKind::Partition);

        assert_eq!(index.len(), 2);
        assert!(index.remove(1));
        assert_eq!(index.len(), 1);
        assert!(index.get(1).is_none());
        assert!(index.get(2).is_some());
    }

    #[test]
    fn test_remove_nonexistent_item() {
        let mut index = LoadedItemsIndex::new(100.0);
        index.insert(1, 50.0, 50.0, 10.0, ItemKind::Node);

        assert!(!index.remove(999));
        assert_eq!(index.len(), 1);
    }

    #[test]
    fn test_query_rect_contains_items() {
        let mut index = LoadedItemsIndex::new(100.0);
        index.insert(1, 50.0, 50.0, 10.0, ItemKind::Node);
        index.insert(2, 150.0, 150.0, 10.0, ItemKind::Partition);
        index.insert(3, 75.0, 75.0, 5.0, ItemKind::Node);

        let results = index.query_rect(30.0, 100.0, 30.0, 100.0);
        assert_eq!(results.len(), 2);
        assert!(results.contains(&1));
        assert!(results.contains(&3));
        assert!(!results.contains(&2));
    }

    #[test]
    fn test_query_rect_empty_region() {
        let mut index = LoadedItemsIndex::new(100.0);
        index.insert(1, 50.0, 50.0, 10.0, ItemKind::Node);
        index.insert(2, 150.0, 150.0, 10.0, ItemKind::Partition);

        let results = index.query_rect(200.0, 300.0, 200.0, 300.0);
        assert!(results.is_empty());
    }

    #[test]
    fn test_hit_test_finds_closest() {
        let mut index = LoadedItemsIndex::new(100.0);
        index.insert(1, 0.0, 0.0, 5.0, ItemKind::Node);
        index.insert(2, 50.0, 0.0, 5.0, ItemKind::Node);
        index.insert(3, 100.0, 0.0, 5.0, ItemKind::Partition);

        // Hit test at (25, 0) with radius 30
        // Distance to item 1: 25, Distance to item 2: 25, Distance to item 3: 75
        // Should find item 1 or 2 (both at same distance, implementation picks first found)
        let result = index.hit_test(25.0, 0.0, 30.0);
        assert!(result.is_some());
        let id = result.unwrap();
        assert!(id == 1 || id == 2);
    }

    #[test]
    fn test_hit_test_no_results() {
        let mut index = LoadedItemsIndex::new(100.0);
        index.insert(1, 0.0, 0.0, 5.0, ItemKind::Node);

        let result = index.hit_test(100.0, 100.0, 10.0);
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
}
