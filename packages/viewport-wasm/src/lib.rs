use std::time::Instant;
use wasm_bindgen::prelude::*;

// Module declarations for tile-based architecture
mod index;
mod layout;

pub use index::{ItemKind, LoadedItemsIndex};
pub use layout::{layout_representatives, LayoutPosition};

/// WASM entry point for viewport calculations
#[wasm_bindgen]
pub struct ViewportCalculator {
    index: Option<LoadedItemsIndex>,
}

#[wasm_bindgen]
impl ViewportCalculator {
    /// Create a new ViewportCalculator
    #[wasm_bindgen(constructor)]
    pub fn new() -> ViewportCalculator {
        ViewportCalculator { index: None }
    }

    /// Insert items (partitions or nodes) into the spatial index from JSON
    ///
    /// # Arguments
    /// * `json` - JSON array of items: `[{id, x, y, radius, kind}, ...]`
    ///
    /// # Returns
    /// Error if JSON parsing fails or item ID already exists
    #[wasm_bindgen]
    pub fn insert_items(&mut self, json: &str) -> Result<(), JsValue> {
        let items: Vec<serde_json::Value> =
            serde_json::from_str(json).map_err(|e| JsValue::from_str(&e.to_string()))?;

        if self.index.is_none() {
            self.index = Some(LoadedItemsIndex::new(256.0));
        }

        let index = self.index.as_mut().unwrap();

        for item in items {
            let id = item["id"]
                .as_u64()
                .ok_or_else(|| JsValue::from_str("Missing or invalid 'id' field"))?;
            let x = item["x"]
                .as_f64()
                .ok_or_else(|| JsValue::from_str("Missing or invalid 'x' field"))? as f32;
            let y = item["y"]
                .as_f64()
                .ok_or_else(|| JsValue::from_str("Missing or invalid 'y' field"))? as f32;
            let radius = item["radius"]
                .as_f64()
                .ok_or_else(|| JsValue::from_str("Missing or invalid 'radius' field"))? as f32;

            let kind_str = item["kind"]
                .as_str()
                .ok_or_else(|| JsValue::from_str("Missing or invalid 'kind' field"))?;

            let kind = match kind_str {
                "PARTITION" => ItemKind::Partition,
                "NODE" => ItemKind::Node,
                _ => return Err(JsValue::from_str("Invalid 'kind' value")),
            };

            index.insert(id, x, y, radius, kind);
        }

        Ok(())
    }

    /// Update an item's position
    ///
    /// # Arguments
    /// * `id` - Item ID
    /// * `x`, `y` - New position
    ///
    /// # Returns
    /// Error if index doesn't exist or item not found
    #[wasm_bindgen]
    pub fn update_item(&mut self, id: u64, x: f32, y: f32) -> Result<(), JsValue> {
        if let Some(index) = &mut self.index {
            if index.update(id, x, y) {
                Ok(())
            } else {
                Err(JsValue::from_str("Item not found"))
            }
        } else {
            Err(JsValue::from_str("Index not initialized"))
        }
    }

    /// Remove an item from the index
    ///
    /// # Arguments
    /// * `id` - Item ID to remove
    ///
    /// # Returns
    /// Error if index doesn't exist or item not found
    #[wasm_bindgen]
    pub fn remove_item(&mut self, id: u64) -> Result<(), JsValue> {
        if let Some(index) = &mut self.index {
            if index.remove(id) {
                Ok(())
            } else {
                Err(JsValue::from_str("Item not found"))
            }
        } else {
            Err(JsValue::from_str("Index not initialized"))
        }
    }

    /// Query for visible items in a rectangular region
    ///
    /// # Arguments
    /// * `min_x`, `max_x`, `min_y`, `max_y` - Viewport bounds
    ///
    /// # Returns
    /// JSON string: `{ids: [u64, ...], queryTimeMs: f64}`
    #[wasm_bindgen]
    pub fn query_visible(
        &self,
        min_x: f32,
        max_x: f32,
        min_y: f32,
        max_y: f32,
    ) -> String {
        let start = Instant::now();

        let ids = if let Some(index) = &self.index {
            index.query_rect(min_x, max_x, min_y, max_y)
        } else {
            Vec::new()
        };

        let query_time = start.elapsed().as_secs_f64() * 1000.0;

        let result = serde_json::json!({
            "ids": ids,
            "queryTimeMs": query_time,
        });

        serde_json::to_string(&result).unwrap_or_else(|_| "{}".to_string())
    }

    /// Hit test at a point with a radius
    ///
    /// # Arguments
    /// * `x`, `y` - Test point
    ///
    /// # Returns
    /// JSON string: `{id: u64}` or `null` if no hit
    #[wasm_bindgen]
    pub fn hit_test(&self, x: f32, y: f32) -> String {
        let result = if let Some(index) = &self.index {
            if let Some(id) = index.hit_test(x, y, 50.0) {
                serde_json::json!({ "id": id })
            } else {
                serde_json::json!(null)
            }
        } else {
            serde_json::json!(null)
        };

        serde_json::to_string(&result).unwrap_or_else(|_| "null".to_string())
    }

    /// Layout representative nodes around a partition
    ///
    /// # Arguments
    /// * `partition_id` - ID of partition (u64)
    /// * `partition_x`, `partition_y` - Partition center
    /// * `partition_radius` - Partition radius
    /// * `rep_ids_json` - JSON array of rep IDs: `[1, 2, 3, ...]`
    ///
    /// # Returns
    /// JSON string: `{positions: [{id, x, y}, ...]}`
    #[wasm_bindgen]
    pub fn layout_reps(
        &self,
        partition_id: u64,
        partition_x: f32,
        partition_y: f32,
        partition_radius: f32,
        rep_ids_json: &str,
    ) -> Result<String, JsValue> {
        let rep_ids: Vec<u64> = serde_json::from_str(rep_ids_json)
            .map_err(|e| JsValue::from_str(&e.to_string()))?;

        let positions = layout_representatives(partition_id, partition_x, partition_y, partition_radius, rep_ids);

        let result = serde_json::json!({ "positions": positions });

        Ok(serde_json::to_string(&result)
            .unwrap_or_else(|_| "{}".to_string()))
    }

    /// Get statistics about the spatial index
    ///
    /// # Returns
    /// JSON string: `{itemCount, gridCells, memoryEstimate}`
    #[wasm_bindgen]
    pub fn get_stats(&self) -> String {
        if let Some(index) = &self.index {
            let result = serde_json::json!({
                "itemCount": index.len(),
                "gridCells": 0,  // TODO: expose grid cell count from LoadedItemsIndex
                "memoryEstimate": 0,  // TODO: estimate memory usage
            });
            serde_json::to_string(&result).unwrap_or_else(|_| "{}".to_string())
        } else {
            "{\"itemCount\":0,\"gridCells\":0,\"memoryEstimate\":0}".to_string()
        }
    }
}
