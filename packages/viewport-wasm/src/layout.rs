use std::f32::consts::PI;

/// Position of a representative node in the layout
#[derive(Clone, Debug, serde::Serialize)]
pub struct LayoutPosition {
    pub id: u64,
    pub x: f32,
    pub y: f32,
}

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
/// Vec<LayoutPosition> with x, y for each rep
pub fn layout_representatives(
    partition_id: u64,
    partition_x: f32,
    partition_y: f32,
    partition_radius: f32,
    mut rep_ids: Vec<u64>,
) -> Vec<LayoutPosition> {
    // Handle empty case
    if rep_ids.is_empty() {
        return Vec::new();
    }

    // Sort rep_ids for deterministic ordering
    rep_ids.sort_unstable();

    // Calculate layout radius (extends outward from partition)
    let layout_radius = partition_radius * 3.0;

    // Calculate starting angle deterministically based on partition_id
    let start_angle = simple_hash(partition_id) * 2.0 * PI;

    let count = rep_ids.len() as f32;
    let angle_step = 2.0 * PI / count;

    // Position each representative around the partition
    rep_ids
        .into_iter()
        .enumerate()
        .map(|(index, id)| {
            let angle = start_angle + (index as f32 * angle_step);
            let x = partition_x + layout_radius * angle.cos();
            let y = partition_y + layout_radius * angle.sin();

            LayoutPosition { id, x, y }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_single_representative() {
        let partition_id = 1;
        let partition_x = 0.0;
        let partition_y = 0.0;
        let partition_radius = 100.0;
        let rep_ids = vec![42];

        let positions = layout_representatives(
            partition_id,
            partition_x,
            partition_y,
            partition_radius,
            rep_ids,
        );

        // Should have exactly one position
        assert_eq!(positions.len(), 1);
        assert_eq!(positions[0].id, 42);

        // Should be positioned at layout_radius distance from partition center
        let distance = (positions[0].x.powi(2) + positions[0].y.powi(2)).sqrt();
        let expected_distance = partition_radius * 3.0;
        assert!((distance - expected_distance).abs() < 0.01);
    }

    #[test]
    fn test_multiple_representatives() {
        let partition_id = 2;
        let partition_x = 50.0;
        let partition_y = 50.0;
        let partition_radius = 100.0;
        let rep_ids = vec![1, 2, 3, 4];

        let positions = layout_representatives(
            partition_id,
            partition_x,
            partition_y,
            partition_radius,
            rep_ids,
        );

        // Should have all 4 positions
        assert_eq!(positions.len(), 4);

        // IDs should be preserved and sorted
        assert_eq!(positions[0].id, 1);
        assert_eq!(positions[1].id, 2);
        assert_eq!(positions[2].id, 3);
        assert_eq!(positions[3].id, 4);

        // All positions should be at layout_radius distance from partition center
        let layout_radius = partition_radius * 3.0;
        for pos in &positions {
            let dx = pos.x - partition_x;
            let dy = pos.y - partition_y;
            let distance = (dx.powi(2) + dy.powi(2)).sqrt();
            assert!((distance - layout_radius).abs() < 0.01);
        }

        // Angles should be evenly spaced (90 degrees apart for 4 reps)
        let expected_angle_diff = 2.0 * PI / 4.0;
        for i in 0..positions.len() {
            let dx1 = positions[i].x - partition_x;
            let dy1 = positions[i].y - partition_y;
            let angle1 = dy1.atan2(dx1);

            let next_i = (i + 1) % positions.len();
            let dx2 = positions[next_i].x - partition_x;
            let dy2 = positions[next_i].y - partition_y;
            let angle2 = dy2.atan2(dx2);

            let angle_diff = (angle2 - angle1).abs();
            let normalized_diff = if angle_diff > PI {
                2.0 * PI - angle_diff
            } else {
                angle_diff
            };

            assert!((normalized_diff - expected_angle_diff).abs() < 0.1);
        }
    }

    #[test]
    fn test_deterministic_layout() {
        let partition_id = 42;
        let partition_x = 100.0;
        let partition_y = 200.0;
        let partition_radius = 50.0;
        let rep_ids = vec![5, 10, 15, 20];

        // Call the function twice with identical inputs
        let positions1 = layout_representatives(
            partition_id,
            partition_x,
            partition_y,
            partition_radius,
            rep_ids.clone(),
        );

        let positions2 = layout_representatives(
            partition_id,
            partition_x,
            partition_y,
            partition_radius,
            rep_ids.clone(),
        );

        // Results should be identical
        assert_eq!(positions1.len(), positions2.len());
        for (p1, p2) in positions1.iter().zip(positions2.iter()) {
            assert_eq!(p1.id, p2.id);
            assert!((p1.x - p2.x).abs() < 0.0001);
            assert!((p1.y - p2.y).abs() < 0.0001);
        }

        // Different partition_id should produce different angles
        let positions3 = layout_representatives(
            partition_id + 1,
            partition_x,
            partition_y,
            partition_radius,
            rep_ids.clone(),
        );

        // At least some positions should be different (highly unlikely to be identical)
        let mut all_same = true;
        for (p1, p3) in positions1.iter().zip(positions3.iter()) {
            if (p1.x - p3.x).abs() > 0.01 || (p1.y - p3.y).abs() > 0.01 {
                all_same = false;
                break;
            }
        }
        assert!(!all_same, "Different partition IDs should produce different layouts");
    }

    #[test]
    fn test_positions_within_layout_radius() {
        let partition_id = 10;
        let partition_x = 0.0;
        let partition_y = 0.0;
        let partition_radius = 100.0;
        let rep_ids = vec![1, 2, 3, 4, 5, 6];

        let positions = layout_representatives(
            partition_id,
            partition_x,
            partition_y,
            partition_radius,
            rep_ids,
        );

        let expected_radius = partition_radius * 3.0;

        // All positions should be at exactly layout_radius distance
        for pos in &positions {
            let dx = pos.x - partition_x;
            let dy = pos.y - partition_y;
            let distance = (dx.powi(2) + dy.powi(2)).sqrt();

            // Allow small floating point tolerance
            assert!(
                (distance - expected_radius).abs() < 0.01,
                "Position {} is at distance {}, expected {}",
                pos.id,
                distance,
                expected_radius
            );
        }
    }
}
