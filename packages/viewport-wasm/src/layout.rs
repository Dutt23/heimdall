use std::f32::consts::PI;
use serde_json::{json, Value};

/// Simple hash function to convert u64 to deterministic f32 in [0.0, 1.0]
fn simple_hash(value: u64) -> f32 {
    ((value.wrapping_mul(2654435761) >> 16) & 0xFF) as f32 / 256.0
}

/// Layout representative nodes in a circle around partition center
/// 
/// # Arguments
/// * `partition_id` - ID of partition (used for deterministic seeding)
/// * `partition_x`, `partition_y` - Center position of partition
/// * `partition_radius` - Radius of partition circle
/// * `rep_ids` - IDs of representative nodes to position
///
/// # Returns
/// Vec of JSON-serializable position objects
pub fn layout_representatives(
    partition_id: u64,
    partition_x: f32,
    partition_y: f32,
    partition_radius: f32,
    mut rep_ids: Vec<u64>,
) -> Vec<Value> {
    // Handle empty case
    if rep_ids.is_empty() {
        return Vec::new();
    }

    // Sort rep_ids for deterministic ordering
    rep_ids.sort_unstable();

    let count = rep_ids.len() as f32;
    let mut result = Vec::new();

    for (i, &rep_id) in rep_ids.iter().enumerate() {
        let angle = 2.0 * PI * (i as f32 / count);

        // Use partition_id for seeding to ensure same partition always lays out consistently
        let radius_jitter = simple_hash(partition_id.wrapping_add(rep_id as u64)) * 0.3;
        let actual_radius = partition_radius * (0.7 + radius_jitter);

        let x = partition_x + actual_radius * angle.cos();
        let y = partition_y + actual_radius * angle.sin();

        result.push(json!({
            "id": rep_id,
            "x": x,
            "y": y,
        }));
    }

    result
}
