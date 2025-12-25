use anyhow::Result;
use deadpool_redis::Pool;
use tracing::info;

use super::keys::BitmapKeys;
use super::relationship::{get_relationship_handler, EntityInfo, RelationshipContext};

pub struct BitmapStore {
    pub pool: Pool,
}

impl BitmapStore {
    pub fn new(pool: Pool) -> Self {
        Self { pool }
    }

    /// Add relationship: subject → resource (generic for all types)
    pub async fn add(
        &self,
        tenant: &str,
        subject_srn: &str,
        resource_srn: &str,
    ) -> Result<()> {
        let (subject_type, subject_id) = Self::extract_type_and_id(subject_srn)?;
        let (resource_type, resource_id) = Self::extract_type_and_id(resource_srn)?;

        let mut conn = self.pool.get().await?;

        let (resource_chunk, resource_offset) = BitmapKeys::chunk_and_offset(resource_id);
        let (subject_chunk, subject_offset) = BitmapKeys::chunk_and_offset(subject_id);

        // Build context
        let ctx = RelationshipContext {
            tenant,
            subject: EntityInfo {
                entity_type: subject_type.to_string(),
                id: subject_id,
                chunk: subject_chunk,
                offset: subject_offset,
            },
            resource: EntityInfo {
                entity_type: resource_type.to_string(),
                id: resource_id,
                chunk: resource_chunk,
                offset: resource_offset,
            },
        };

        let handler = get_relationship_handler(subject_type, resource_type);

        let mut pipe = redis::pipe();
        pipe.atomic();

        handler.queue_add(&mut pipe, &ctx);

        pipe.query_async::<_, ()>(&mut *conn).await?;

        info!("Added: {} → {}", subject_srn, resource_srn);

        Ok(())
    }

    /// Batch add relationships: processes all relationships in a single pipeline
    pub async fn add_batch(
        &self,
        relationships: &[(String, String, String)], // (tenant, subject_srn, resource_srn)
    ) -> Result<Vec<Result<(), String>>> {
        if relationships.is_empty() {
            return Ok(vec![]);
        }

        let mut conn = self.pool.get().await?;
        let mut pipe = redis::pipe();
        pipe.atomic();

        let mut results = Vec::with_capacity(relationships.len());

        // Queue all relationships in one pipeline
        for (tenant, subject_srn, resource_srn) in relationships {
            match Self::extract_type_and_id(subject_srn) {
                Ok((subject_type, subject_id)) => {
                    match Self::extract_type_and_id(resource_srn) {
                        Ok((resource_type, resource_id)) => {
                            let (resource_chunk, resource_offset) = BitmapKeys::chunk_and_offset(resource_id);
                            let (subject_chunk, subject_offset) = BitmapKeys::chunk_and_offset(subject_id);

                            let ctx = RelationshipContext {
                                tenant,
                                subject: EntityInfo {
                                    entity_type: subject_type.to_string(),
                                    id: subject_id,
                                    chunk: subject_chunk,
                                    offset: subject_offset,
                                },
                                resource: EntityInfo {
                                    entity_type: resource_type.to_string(),
                                    id: resource_id,
                                    chunk: resource_chunk,
                                    offset: resource_offset,
                                },
                            };

                            let handler = get_relationship_handler(subject_type, resource_type);
                            handler.queue_add(&mut pipe, &ctx);
                            results.push(Ok(()));
                        }
                        Err(e) => {
                            results.push(Err(format!("Invalid resource SRN {}: {}", resource_srn, e)));
                        }
                    }
                }
                Err(e) => {
                    results.push(Err(format!("Invalid subject SRN {}: {}", subject_srn, e)));
                }
            }
        }

        // Execute entire pipeline at once
        pipe.query_async::<_, ()>(&mut *conn).await?;

        info!("Batch added {} relationships", relationships.len());

        Ok(results)
    }

    /// Remove relationship: subject → resource (generic for all types)
    pub async fn remove(
        &self,
        tenant: &str,
        subject_srn: &str,
        resource_srn: &str,
    ) -> Result<()> {
        let (subject_type, subject_id) = Self::extract_type_and_id(subject_srn)?;
        let (resource_type, resource_id) = Self::extract_type_and_id(resource_srn)?;

        let mut conn = self.pool.get().await?;

        let (resource_chunk, resource_offset) = BitmapKeys::chunk_and_offset(resource_id);
        let (subject_chunk, subject_offset) = BitmapKeys::chunk_and_offset(subject_id);

        let ctx = RelationshipContext {
            tenant,
            subject: EntityInfo {
                entity_type: subject_type.to_string(),
                id: subject_id,
                chunk: subject_chunk,
                offset: subject_offset,
            },
            resource: EntityInfo {
                entity_type: resource_type.to_string(),
                id: resource_id,
                chunk: resource_chunk,
                offset: resource_offset,
            },
        };

        let handler = get_relationship_handler(subject_type, resource_type);

        let mut pipe = redis::pipe();
        pipe.atomic();

        handler.queue_remove(&mut pipe, &ctx);

        pipe.query_async::<_, ()>(&mut *conn).await?;

        Ok(())
    }

    // Helper: Extract type and numeric ID from SRN
    pub fn extract_type_and_id(srn: &str) -> Result<(&str, u32)> {
        let parts: Vec<&str> = srn.split(':').collect();
        if parts.len() < 2 {
            anyhow::bail!("Invalid SRN format: {}", srn);
        }

        let entity_type = parts[0];
        let id_part = parts[parts.len() - 1];
        let numeric_str = id_part.trim_start_matches(|c: char| !c.is_numeric());
        let numeric_id = numeric_str.parse::<u32>()
            .map_err(|_| anyhow::anyhow!("Failed to parse numeric ID from SRN: {}", srn))?;

        Ok((entity_type, numeric_id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_type_and_id() {
        let (typ, id) = BitmapStore::extract_type_and_id("grid:r_9001").unwrap();
        assert_eq!(typ, "grid");
        assert_eq!(id, 9001);
    }
}
