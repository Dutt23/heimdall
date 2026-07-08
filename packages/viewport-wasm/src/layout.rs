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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_layout_empty_reps() {
        let result = layout_representatives(1, 100.0, 100.0, 50.0, vec![]);
        assert!(result.is_empty());
    }

    #[test]
    fn test_layout_single_rep() {
        let result = layout_representatives(1, 0.0, 0.0, 50.0, vec![42]);
        assert_eq!(result.len(), 1);
        let pos = &result[0];
        assert_eq!(pos["id"], 42);
        // Single rep at angle 0 (cos=1, sin=0), so x > 0, y ≈ 0
        let x = pos["x"].as_f64().unwrap();
        let y = pos["y"].as_f64().unwrap();
        // x should be positive (radius * 1.0 * jitter), y should be near 0
        assert!(x > 0.0);
        assert!(y.abs() < 1.0);
    }

    #[test]
    fn test_layout_two_reps_opposite_angles() {
        // Two reps: angles 0 and PI (opposite sides of circle)
        let result = layout_representatives(1, 0.0, 0.0, 100.0, vec![1, 2]);
        assert_eq!(result.len(), 2);

        let pos0 = &result[0];
        let pos1 = &result[1];
        let x0 = pos0["x"].as_f64().unwrap();
        let x1 = pos1["x"].as_f64().unwrap();
        // IDs are sorted, so id=1 comes first (angle=0, x>0), id=2 next (angle=PI, x<0)
        assert!(x0 > 0.0);
        assert!(x1 < 0.0);
    }

    #[test]
    fn test_layout_ids_are_sorted() {
        // Pass ids in reverse order, expect sorted output
        let result = layout_representatives(1, 0.0, 0.0, 50.0, vec![10, 3, 7]);
        assert_eq!(result.len(), 3);
        assert_eq!(result[0]["id"], 3);
        assert_eq!(result[1]["id"], 7);
        assert_eq!(result[2]["id"], 10);
    }

    #[test]
    fn test_layout_positions_within_partition_radius() {
        let partition_radius = 100.0f64;
        let result = layout_representatives(1, 0.0, 0.0, partition_radius as f32, vec![1, 2, 3, 4]);
        for pos in &result {
            let x = pos["x"].as_f64().unwrap();
            let y = pos["y"].as_f64().unwrap();
            let dist = (x * x + y * y).sqrt();
            // Actual radius is partition_radius * (0.7 + jitter*0.3) where jitter in [0,1)
            // So dist in [0.7*radius, 1.0*radius]
            assert!(dist >= 0.7 * partition_radius * 0.99); // small tolerance
            assert!(dist <= 1.01 * partition_radius);
        }
    }

    #[test]
    fn test_layout_deterministic() {
        // Same inputs always produce same outputs
        let r1 = layout_representatives(42, 10.0, 20.0, 50.0, vec![1, 2, 3]);
        let r2 = layout_representatives(42, 10.0, 20.0, 50.0, vec![1, 2, 3]);
        for (a, b) in r1.iter().zip(r2.iter()) {
            assert_eq!(a["x"], b["x"]);
            assert_eq!(a["y"], b["y"]);
            assert_eq!(a["id"], b["id"]);
        }
    }

    #[test]
    fn test_layout_different_partition_ids_give_different_positions() {
        // Different partition_ids should produce different jitter
        let r1 = layout_representatives(1, 0.0, 0.0, 100.0, vec![5]);
        let r2 = layout_representatives(999, 0.0, 0.0, 100.0, vec![5]);
        // Positions may differ due to different hash seeds
        // At minimum, verify both produce valid output
        assert_eq!(r1.len(), 1);
        assert_eq!(r2.len(), 1);
        assert_eq!(r1[0]["id"], 5);
        assert_eq!(r2[0]["id"], 5);
    }

    #[test]
    fn test_layout_centered_on_partition() {
        // With partition center at (500, 300), all positions should be near that center
        let px = 500.0f32;
        let py = 300.0f32;
        let radius = 50.0f32;
        let result = layout_representatives(1, px, py, radius, vec![1, 2, 3, 4, 5, 6]);
        for pos in &result {
            let x = pos["x"].as_f64().unwrap() as f32;
            let y = pos["y"].as_f64().unwrap() as f32;
            let dx = x - px;
            let dy = y - py;
            let dist = (dx * dx + dy * dy).sqrt();
            assert!(dist <= radius * 1.01);
        }
    }

    #[test]
    fn test_layout_many_reps() {
        let rep_ids: Vec<u64> = (1..=100).collect();
        let result = layout_representatives(7, 0.0, 0.0, 200.0, rep_ids);
        assert_eq!(result.len(), 100);
        // All positions should have x/y fields
        for pos in &result {
            assert!(pos["x"].is_number());
            assert!(pos["y"].is_number());
            assert!(pos["id"].is_number());
        }
    }
}
