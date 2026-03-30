use wasm_bindgen::prelude::*;

// Module declarations for tile-based architecture
mod index;
mod layout;

use index::ItemKind;
use index::LoadedItemsIndex;
use layout::layout_representatives;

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
    /// Empty string on success, error message on failure
    #[wasm_bindgen]
    pub fn insert_items(&mut self, json: &str) -> String {
        let items: Vec<serde_json::Value> = match serde_json::from_str(json) {
            Ok(v) => v,
            Err(e) => return format!("JSON parse error: {}", e),
        };

        if self.index.is_none() {
            self.index = Some(LoadedItemsIndex::new(256.0));
        }

        let index = self.index.as_mut().unwrap();

        for item in items {
            let id = match item["id"].as_u64() {
                Some(v) => v,
                None => return "Missing or invalid 'id' field".to_string(),
            };

            let x = match item["x"].as_f64() {
                Some(v) => v as f32,
                None => return "Missing or invalid 'x' field".to_string(),
            };

            let y = match item["y"].as_f64() {
                Some(v) => v as f32,
                None => return "Missing or invalid 'y' field".to_string(),
            };

            let radius = match item["radius"].as_f64() {
                Some(v) => v as f32,
                None => return "Missing or invalid 'radius' field".to_string(),
            };

            let kind_str = match item["kind"].as_str() {
                Some(v) => v,
                None => return "Missing or invalid 'kind' field".to_string(),
            };

            let kind = match kind_str {
                "PARTITION" => ItemKind::Partition,
                "NODE" => ItemKind::Node,
                _ => return "Invalid 'kind' value".to_string(),
            };

            index.insert(id, x, y, radius, kind);
        }

        String::new()  // empty string indicates success
    }

    /// Update an item's position
    ///
    /// # Arguments
    /// * `id` - Item ID
    /// * `x`, `y` - New position
    ///
    /// # Returns
    /// Empty string on success, error message on failure
    #[wasm_bindgen]
    pub fn update_item(&mut self, id: u64, x: f32, y: f32) -> String {
        if let Some(index) = &mut self.index {
            if index.update(id, x, y) {
                String::new()
            } else {
                "Item not found".to_string()
            }
        } else {
            "Index not initialized".to_string()
        }
    }

    /// Remove an item from the index
    ///
    /// # Arguments
    /// * `id` - Item ID to remove
    ///
    /// # Returns
    /// Empty string on success, error message on failure
    #[wasm_bindgen]
    pub fn remove_item(&mut self, id: u64) -> String {
        if let Some(index) = &mut self.index {
            if index.remove(id) {
                String::new()
            } else {
                "Item not found".to_string()
            }
        } else {
            "Index not initialized".to_string()
        }
    }

    /// Query for visible items in a rectangular region
    ///
    /// # Arguments
    /// * `min_x`, `max_x`, `min_y`, `max_y` - Viewport bounds
    ///
    /// # Returns
    /// JSON string: `{ids: [u64, ...]}`
    #[wasm_bindgen]
    pub fn query_visible(
        &self,
        min_x: f32,
        max_x: f32,
        min_y: f32,
        max_y: f32,
    ) -> String {
        let ids = if let Some(index) = &self.index {
            index.query_rect(min_x, max_x, min_y, max_y)
        } else {
            Vec::new()
        };

        let result = serde_json::json!({
            "ids": ids,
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
    ) -> String {
        let rep_ids: Vec<u64> = match serde_json::from_str(rep_ids_json) {
            Ok(v) => v,
            Err(_) => return "{}".to_string(),
        };

        let positions = layout_representatives(partition_id, partition_x, partition_y, partition_radius, rep_ids);

        let result = serde_json::json!({ "positions": positions });

        serde_json::to_string(&result)
            .unwrap_or_else(|_| "{}".to_string())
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

#[cfg(test)]
mod tests {
    use super::*;

    fn make_item_json(id: u64, x: f32, y: f32, radius: f32, kind: &str) -> String {
        format!(
            r#"[{{"id":{id},"x":{x},"y":{y},"radius":{radius},"kind":"{kind}"}}]"#,
            id = id, x = x, y = y, radius = radius, kind = kind
        )
    }

    fn make_items_json(items: &[(u64, f32, f32, f32, &str)]) -> String {
        let parts: Vec<String> = items
            .iter()
            .map(|(id, x, y, r, k)| {
                format!(r#"{{"id":{id},"x":{x},"y":{y},"radius":{r},"kind":"{k}"}}"#,
                    id=id, x=x, y=y, r=r, k=k)
            })
            .collect();
        format!("[{}]", parts.join(","))
    }

    // --- insert_items FFI ---

    #[test]
    fn test_insert_items_success() {
        let mut calc = ViewportCalculator::new();
        let json = make_item_json(1, 100.0, 100.0, 10.0, "NODE");
        let err = calc.insert_items(&json);
        assert!(err.is_empty(), "Expected success but got: {}", err);
    }

    #[test]
    fn test_insert_items_partition_kind() {
        let mut calc = ViewportCalculator::new();
        let json = make_item_json(2, 50.0, 50.0, 20.0, "PARTITION");
        let err = calc.insert_items(&json);
        assert!(err.is_empty(), "Expected success but got: {}", err);
    }

    #[test]
    fn test_insert_items_invalid_json() {
        let mut calc = ViewportCalculator::new();
        let err = calc.insert_items("not valid json");
        assert!(err.contains("JSON parse error"));
    }

    #[test]
    fn test_insert_items_missing_id() {
        let mut calc = ViewportCalculator::new();
        let err = calc.insert_items(r#"[{"x":1.0,"y":1.0,"radius":5.0,"kind":"NODE"}]"#);
        assert!(err.contains("Missing or invalid 'id' field"));
    }

    #[test]
    fn test_insert_items_missing_x() {
        let mut calc = ViewportCalculator::new();
        let err = calc.insert_items(r#"[{"id":1,"y":1.0,"radius":5.0,"kind":"NODE"}]"#);
        assert!(err.contains("Missing or invalid 'x' field"));
    }

    #[test]
    fn test_insert_items_missing_y() {
        let mut calc = ViewportCalculator::new();
        let err = calc.insert_items(r#"[{"id":1,"x":1.0,"radius":5.0,"kind":"NODE"}]"#);
        assert!(err.contains("Missing or invalid 'y' field"));
    }

    #[test]
    fn test_insert_items_missing_radius() {
        let mut calc = ViewportCalculator::new();
        let err = calc.insert_items(r#"[{"id":1,"x":1.0,"y":1.0,"kind":"NODE"}]"#);
        assert!(err.contains("Missing or invalid 'radius' field"));
    }

    #[test]
    fn test_insert_items_missing_kind() {
        let mut calc = ViewportCalculator::new();
        let err = calc.insert_items(r#"[{"id":1,"x":1.0,"y":1.0,"radius":5.0}]"#);
        assert!(err.contains("Missing or invalid 'kind' field"));
    }

    #[test]
    fn test_insert_items_invalid_kind() {
        let mut calc = ViewportCalculator::new();
        let err = calc.insert_items(r#"[{"id":1,"x":1.0,"y":1.0,"radius":5.0,"kind":"INVALID"}]"#);
        assert!(err.contains("Invalid 'kind' value"));
    }

    #[test]
    fn test_insert_items_empty_array() {
        let mut calc = ViewportCalculator::new();
        let err = calc.insert_items("[]");
        assert!(err.is_empty(), "Empty array should succeed");
    }

    #[test]
    fn test_insert_items_bulk_1000() {
        let mut calc = ViewportCalculator::new();
        let items: Vec<(u64, f32, f32, f32, &str)> = (0u64..1000)
            .map(|i| (i, (i % 100) as f32 * 10.0, (i / 100) as f32 * 10.0, 5.0, "NODE"))
            .collect();
        let json = make_items_json(&items);
        let err = calc.insert_items(&json);
        assert!(err.is_empty(), "Bulk insert failed: {}", err);
    }

    // --- query_visible FFI ---

    #[test]
    fn test_query_visible_no_index() {
        let calc = ViewportCalculator::new();
        let result = calc.query_visible(0.0, 100.0, 0.0, 100.0);
        let parsed: serde_json::Value = serde_json::from_str(&result).unwrap();
        assert_eq!(parsed["ids"].as_array().unwrap().len(), 0);
    }

    #[test]
    fn test_query_visible_finds_items() {
        let mut calc = ViewportCalculator::new();
        let items = vec![
            (1u64, 50.0f32, 50.0f32, 5.0f32, "NODE"),
            (2u64, 150.0f32, 150.0f32, 5.0f32, "PARTITION"),
        ];
        calc.insert_items(&make_items_json(&items));

        let result = calc.query_visible(0.0, 100.0, 0.0, 100.0);
        let parsed: serde_json::Value = serde_json::from_str(&result).unwrap();
        let ids = parsed["ids"].as_array().unwrap();
        assert_eq!(ids.len(), 1);
        assert_eq!(ids[0].as_u64().unwrap(), 1);
    }

    #[test]
    fn test_query_visible_all_items_in_viewport() {
        let mut calc = ViewportCalculator::new();
        let items: Vec<(u64, f32, f32, f32, &str)> = (1u64..=5)
            .map(|i| (i, i as f32 * 10.0, i as f32 * 10.0, 3.0, "NODE"))
            .collect();
        calc.insert_items(&make_items_json(&items));

        let result = calc.query_visible(0.0, 100.0, 0.0, 100.0);
        let parsed: serde_json::Value = serde_json::from_str(&result).unwrap();
        assert_eq!(parsed["ids"].as_array().unwrap().len(), 5);
    }

    #[test]
    fn test_query_visible_viewport_larger_than_data() {
        let mut calc = ViewportCalculator::new();
        let items = vec![(1u64, 50.0f32, 50.0f32, 5.0f32, "NODE")];
        calc.insert_items(&make_items_json(&items));

        let result = calc.query_visible(-99999.0, 99999.0, -99999.0, 99999.0);
        let parsed: serde_json::Value = serde_json::from_str(&result).unwrap();
        assert_eq!(parsed["ids"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn test_query_visible_out_of_bounds_returns_empty() {
        let mut calc = ViewportCalculator::new();
        let items = vec![(1u64, 50.0f32, 50.0f32, 5.0f32, "NODE")];
        calc.insert_items(&make_items_json(&items));

        let result = calc.query_visible(1000.0, 2000.0, 1000.0, 2000.0);
        let parsed: serde_json::Value = serde_json::from_str(&result).unwrap();
        assert_eq!(parsed["ids"].as_array().unwrap().len(), 0);
    }

    #[test]
    fn test_query_visible_returns_valid_json() {
        let calc = ViewportCalculator::new();
        let result = calc.query_visible(0.0, 100.0, 0.0, 100.0);
        let parsed: Result<serde_json::Value, _> = serde_json::from_str(&result);
        assert!(parsed.is_ok());
        assert!(parsed.unwrap()["ids"].is_array());
    }

    #[test]
    fn test_query_visible_u64_ids_marshaled() {
        let mut calc = ViewportCalculator::new();
        // Use a large u64 ID to verify marshaling
        let large_id = 9_999_999_999u64;
        let json = format!(
            r#"[{{"id":{id},"x":50.0,"y":50.0,"radius":5.0,"kind":"NODE"}}]"#,
            id = large_id
        );
        calc.insert_items(&json);

        let result = calc.query_visible(0.0, 100.0, 0.0, 100.0);
        let parsed: serde_json::Value = serde_json::from_str(&result).unwrap();
        let ids = parsed["ids"].as_array().unwrap();
        assert_eq!(ids.len(), 1);
        assert_eq!(ids[0].as_u64().unwrap(), large_id);
    }

    // --- hit_test FFI ---

    #[test]
    fn test_hit_test_no_index_returns_null() {
        let calc = ViewportCalculator::new();
        let result = calc.hit_test(0.0, 0.0);
        assert_eq!(result, "null");
    }

    #[test]
    fn test_hit_test_finds_item() {
        let mut calc = ViewportCalculator::new();
        let items = vec![(1u64, 50.0f32, 50.0f32, 10.0f32, "NODE")];
        calc.insert_items(&make_items_json(&items));

        let result = calc.hit_test(50.0, 50.0);
        let parsed: serde_json::Value = serde_json::from_str(&result).unwrap();
        assert!(!parsed.is_null());
        assert_eq!(parsed["id"].as_u64().unwrap(), 1);
    }

    #[test]
    fn test_hit_test_miss_returns_null() {
        let mut calc = ViewportCalculator::new();
        let items = vec![(1u64, 50.0f32, 50.0f32, 5.0f32, "NODE")];
        calc.insert_items(&make_items_json(&items));

        // Hit test far from item (distance ~707, radius 50 used internally)
        // Item at (50,50) radius 5, search radius 50: (500-50)^2+(500-50)^2 = 450^2*2 >> (50+5)^2
        let result = calc.hit_test(500.0, 500.0);
        let parsed: serde_json::Value = serde_json::from_str(&result).unwrap();
        assert!(parsed.is_null());
    }

    #[test]
    fn test_hit_test_returns_valid_json() {
        let calc = ViewportCalculator::new();
        let result = calc.hit_test(0.0, 0.0);
        let parsed: Result<serde_json::Value, _> = serde_json::from_str(&result);
        assert!(parsed.is_ok());
    }

    // --- update_item FFI ---

    #[test]
    fn test_update_item_no_index() {
        let mut calc = ViewportCalculator::new();
        let err = calc.update_item(1, 10.0, 10.0);
        assert!(err.contains("Index not initialized"));
    }

    #[test]
    fn test_update_item_not_found() {
        let mut calc = ViewportCalculator::new();
        let items = vec![(1u64, 50.0f32, 50.0f32, 5.0f32, "NODE")];
        calc.insert_items(&make_items_json(&items));
        let err = calc.update_item(999, 10.0, 10.0);
        assert!(err.contains("Item not found"));
    }

    #[test]
    fn test_update_item_success() {
        let mut calc = ViewportCalculator::new();
        let items = vec![(1u64, 50.0f32, 50.0f32, 5.0f32, "NODE")];
        calc.insert_items(&make_items_json(&items));
        let err = calc.update_item(1, 200.0, 200.0);
        assert!(err.is_empty(), "Expected success but got: {}", err);

        // Item should now be at new position
        let result = calc.query_visible(150.0, 250.0, 150.0, 250.0);
        let parsed: serde_json::Value = serde_json::from_str(&result).unwrap();
        assert_eq!(parsed["ids"].as_array().unwrap().len(), 1);
    }

    // --- remove_item FFI ---

    #[test]
    fn test_remove_item_no_index() {
        let mut calc = ViewportCalculator::new();
        let err = calc.remove_item(1);
        assert!(err.contains("Index not initialized"));
    }

    #[test]
    fn test_remove_item_not_found() {
        let mut calc = ViewportCalculator::new();
        let items = vec![(1u64, 50.0f32, 50.0f32, 5.0f32, "NODE")];
        calc.insert_items(&make_items_json(&items));
        let err = calc.remove_item(999);
        assert!(err.contains("Item not found"));
    }

    #[test]
    fn test_remove_item_success() {
        let mut calc = ViewportCalculator::new();
        let items = vec![(1u64, 50.0f32, 50.0f32, 5.0f32, "NODE")];
        calc.insert_items(&make_items_json(&items));
        let err = calc.remove_item(1);
        assert!(err.is_empty(), "Expected success but got: {}", err);

        // Item should no longer appear in queries
        let result = calc.query_visible(0.0, 100.0, 0.0, 100.0);
        let parsed: serde_json::Value = serde_json::from_str(&result).unwrap();
        assert_eq!(parsed["ids"].as_array().unwrap().len(), 0);
    }

    // --- get_stats FFI ---

    #[test]
    fn test_get_stats_no_index() {
        let calc = ViewportCalculator::new();
        let result = calc.get_stats();
        let parsed: serde_json::Value = serde_json::from_str(&result).unwrap();
        assert_eq!(parsed["itemCount"].as_u64().unwrap(), 0);
    }

    #[test]
    fn test_get_stats_with_items() {
        let mut calc = ViewportCalculator::new();
        let items: Vec<(u64, f32, f32, f32, &str)> = (1u64..=5)
            .map(|i| (i, i as f32 * 10.0, 0.0, 3.0, "NODE"))
            .collect();
        calc.insert_items(&make_items_json(&items));
        let result = calc.get_stats();
        let parsed: serde_json::Value = serde_json::from_str(&result).unwrap();
        assert_eq!(parsed["itemCount"].as_u64().unwrap(), 5);
    }

    // --- layout_reps FFI ---

    #[test]
    fn test_layout_reps_success() {
        let calc = ViewportCalculator::new();
        let result = calc.layout_reps(1, 0.0, 0.0, 100.0, "[1,2,3]");
        let parsed: serde_json::Value = serde_json::from_str(&result).unwrap();
        let positions = parsed["positions"].as_array().unwrap();
        assert_eq!(positions.len(), 3);
    }

    #[test]
    fn test_layout_reps_empty_ids() {
        let calc = ViewportCalculator::new();
        let result = calc.layout_reps(1, 0.0, 0.0, 100.0, "[]");
        let parsed: serde_json::Value = serde_json::from_str(&result).unwrap();
        let positions = parsed["positions"].as_array().unwrap();
        assert!(positions.is_empty());
    }

    #[test]
    fn test_layout_reps_invalid_json() {
        let calc = ViewportCalculator::new();
        let result = calc.layout_reps(1, 0.0, 0.0, 100.0, "not json");
        // Should return fallback "{}"
        assert_eq!(result, "{}");
    }

    #[test]
    fn test_layout_reps_positions_have_required_fields() {
        let calc = ViewportCalculator::new();
        let result = calc.layout_reps(1, 100.0, 200.0, 50.0, "[10,20]");
        let parsed: serde_json::Value = serde_json::from_str(&result).unwrap();
        let positions = parsed["positions"].as_array().unwrap();
        for pos in positions {
            assert!(pos["id"].is_number());
            assert!(pos["x"].is_number());
            assert!(pos["y"].is_number());
        }
    }

    // --- Memory lifecycle / state isolation ---

    #[test]
    fn test_multiple_insert_calls_accumulate() {
        let mut calc = ViewportCalculator::new();
        calc.insert_items(&make_item_json(1, 10.0, 10.0, 5.0, "NODE"));
        calc.insert_items(&make_item_json(2, 20.0, 20.0, 5.0, "NODE"));
        let stats: serde_json::Value = serde_json::from_str(&calc.get_stats()).unwrap();
        assert_eq!(stats["itemCount"].as_u64().unwrap(), 2);
    }

    #[test]
    fn test_new_calculator_has_empty_state() {
        let calc = ViewportCalculator::new();
        let stats: serde_json::Value = serde_json::from_str(&calc.get_stats()).unwrap();
        assert_eq!(stats["itemCount"].as_u64().unwrap(), 0);
        let vis: serde_json::Value =
            serde_json::from_str(&calc.query_visible(-9999.0, 9999.0, -9999.0, 9999.0)).unwrap();
        assert_eq!(vis["ids"].as_array().unwrap().len(), 0);
    }

    #[test]
    fn test_two_calculators_independent() {
        let mut c1 = ViewportCalculator::new();
        let mut c2 = ViewportCalculator::new();
        c1.insert_items(&make_item_json(1, 50.0, 50.0, 5.0, "NODE"));
        // c2 should have no items
        let stats: serde_json::Value = serde_json::from_str(&c2.get_stats()).unwrap();
        assert_eq!(stats["itemCount"].as_u64().unwrap(), 0);
        // Insert different item into c2
        c2.insert_items(&make_item_json(99, 200.0, 200.0, 5.0, "PARTITION"));
        let s1: serde_json::Value = serde_json::from_str(&c1.get_stats()).unwrap();
        let s2: serde_json::Value = serde_json::from_str(&c2.get_stats()).unwrap();
        assert_eq!(s1["itemCount"].as_u64().unwrap(), 1);
        assert_eq!(s2["itemCount"].as_u64().unwrap(), 1);
    }
}
