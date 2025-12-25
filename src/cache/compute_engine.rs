use anyhow::Result;
use deadpool_redis::Pool;
use redis::AsyncCommands;
use tracing::{info, instrument, debug};
use std::env;

use super::keys::BitmapKeys;
use super::bitmap_utils::{bitwise_and, extract_set_bits, check_bit};

pub struct ComputeEngine {
    pool: Pool,
    wrapper: std::sync::Arc<super::redis_wrapper::RedisWrapper>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct PairToCheck {
    pub principal_id: u32,
    pub principal_type: &'static str,
    pub scope_id: u32,
    pub scope_type: &'static str,
    pub is_transitive: bool,
}

// Helper: Entity with ID and type
struct Entity {
    id: u32,
    entity_type: &'static str,
}

impl ComputeEngine {
    pub fn new(pool: Pool) -> Self {
        let cache_ttl_secs = std::env::var("BITMAP_CACHE_TTL_SECS")
            .unwrap_or_else(|_| "5".to_string())
            .parse::<u64>()
            .unwrap_or(5);

        let wrapper = std::sync::Arc::new(super::redis_wrapper::RedisWrapper::new(
            pool.clone(),
            cache_ttl_secs,
        ));

        Self { pool, wrapper }
    }

    /// Main entry point: compute all pairs for authorization check
    #[instrument(skip(self), fields(tenant, subject_srn, resource_srn))]
    pub async fn compute_pairs(
        &self,
        tenant: &str,
        subject_srn: &str,
        resource_srn: &str,
    ) -> Result<Vec<PairToCheck>> {
        let start = std::time::Instant::now();

        let (subject_type, subject_id) = extract_type_and_id(subject_srn)?;
        let (resource_type, resource_id) = extract_type_and_id(resource_srn)?;

        info!("Computing: {}:{} on {}:{}", subject_type, subject_id, resource_type, resource_id);

        // Step 1: Expand principals (IDs only)
        let step1_start = std::time::Instant::now();
        let mut principal_entities = vec![Entity {
            id: subject_id,
            entity_type: if subject_type.contains("user") { "user" } else { "group" },
        }];

        if subject_type.contains("user") {
            let groups = self.get_user_groups(tenant, subject_id).await?;
            for group_id in groups {
                principal_entities.push(Entity {
                    id: group_id,
                    entity_type: "group",
                });
            }
        }

        let group_ids: Vec<u32> = principal_entities
            .iter()
            .filter(|e| e.entity_type == "group")
            .map(|e| e.id)
            .collect();

        info!("⏱ Step 1 (get groups): {:?} - {} principals", step1_start.elapsed(), principal_entities.len());

        // Step 2: Expand resource to scopes and get validated pairs
        let step2_start = std::time::Instant::now();
        let (direct_scopes, validated_transitive_pairs) = match resource_type {
            "grid" | "dashboard" => self.expand_grid_resource(tenant, resource_id, &group_ids).await?,
            "collection" => self.expand_collection_resource(tenant, resource_id, &group_ids).await?,
            "workspace" => self.expand_workspace_resource(tenant, resource_id, &group_ids).await?,
            "portfolio" => {
                let direct = vec![Entity { id: resource_id, entity_type: "portfolio" }];
                (direct, Vec::new())
            }
            _ => (vec![Entity { id: resource_id, entity_type: if resource_type.contains("grid") { "grid" } else { "unknown" } }], Vec::new()),
        };

        info!("⏱ Step 2 (expand resource): {:?} - {} direct scopes, {} validated pairs",
              step2_start.elapsed(), direct_scopes.len(), validated_transitive_pairs.len());

        // Step 3: Build pairs
        // Optimize: Pre-allocate with estimated capacity
        let estimated_pairs = validated_transitive_pairs.len() + direct_scopes.len() * principal_entities.len();
        let mut pairs = Vec::with_capacity(estimated_pairs);

        // Direct pairs (is_transitive = false) - still need to check these (small number)
        for principal in &principal_entities {
            for scope in &direct_scopes {
                if self.check_grant_exists(tenant, principal, scope).await? {
                    pairs.push(PairToCheck {
                        principal_id: principal.id,
                        principal_type: principal.entity_type,
                        scope_id: scope.id,
                        scope_type: scope.entity_type,
                        is_transitive: false,
                    });
                }
            }
        }

        // Transitive pairs (is_transitive = true) - ALREADY VALIDATED during intersection!
        for (group_id, scope_id, scope_type) in validated_transitive_pairs {
            pairs.push(PairToCheck {
                principal_id: group_id,
                principal_type: "group",
                scope_id,
                scope_type,
                is_transitive: true,
            });
        }

        // Deduplicate pairs (workspace/portfolio cascade creates duplicates)
        let before_dedup = pairs.len();
        pairs.sort_unstable_by(|a, b| {
            (a.principal_id, a.scope_type, a.scope_id)
                .cmp(&(b.principal_id, b.scope_type, b.scope_id))
        });
        pairs.dedup_by(|a, b| {
            a.principal_id == b.principal_id
                && a.scope_type == b.scope_type
                && a.scope_id == b.scope_id
        });

        info!("⏱ TOTAL TIME: {:?} - {} pairs returned (eliminated {} duplicates)",
              start.elapsed(), pairs.len(), before_dedup - pairs.len());

        Ok(pairs)
    }

    /// Expand grid resource (Sources 3-6 direct, 7-12 transitive)
    /// Returns (direct_scopes, validated_transitive_pairs)
    /// validated_transitive_pairs are (group_id, scope_id, scope_type) that passed intersection
    #[instrument(skip(self, group_ids), fields(tenant, grid_id, num_groups = group_ids.len()))]
    async fn expand_grid_resource(
        &self,
        tenant: &str,
        grid_id: u32,
        group_ids: &[u32],
    ) -> Result<(Vec<Entity>, Vec<(u32, u32, &'static str)>)> {
        let _expand_start = std::time::Instant::now();
        // Optimize: Pre-allocate with estimated capacity
        let mut direct = Vec::with_capacity(50);  // Typically small
        let mut validated_pairs = Vec::with_capacity(10000);  // Typically large

        // Direct: Grid's workspace (still need to check these - small number)
        let t1 = std::time::Instant::now();
        let workspace_pairs = self.find_matched_resources(tenant, "grid", grid_id, "workspace", group_ids).await?;
        info!("  ⏱ find_matched_resources(workspace): {:?}", t1.elapsed());

        let mut workspace_ids: Vec<u32> = workspace_pairs.iter().map(|(_, ws_id)| *ws_id).collect();
        workspace_ids.sort();
        workspace_ids.dedup();

        for ws_id in &workspace_ids {
            direct.push(Entity { id: *ws_id, entity_type: "workspace" });
        }

        // Direct: Workspace's portfolios
        let t2 = std::time::Instant::now();
        for ws_id in &workspace_ids {
            let pf_pairs = self.find_matched_resources(tenant, "workspace", *ws_id, "portfolio", group_ids).await?;
            let pf_ids: Vec<u32> = pf_pairs.iter().map(|(_, pf_id)| *pf_id).collect();
            for pf_id in pf_ids {
                direct.push(Entity { id: pf_id, entity_type: "portfolio" });
            }
        }
        info!("  ⏱ find_matched_resources(portfolio): {:?}", t2.elapsed());

        // Transitive: Collections (ALREADY VALIDATED!)
        let t3 = std::time::Instant::now();
        let collection_pairs = self.find_matched_resources(tenant, "grid", grid_id, "collection", group_ids).await?;
        info!("  ⏱ find_matched_resources(collection): {:?} - {} pairs", t3.elapsed(), collection_pairs.len());

        for (group_id, coll_id) in &collection_pairs {
            validated_pairs.push((*group_id, *coll_id, "collection"));
        }

        // Cascading: Collection workspaces (FETCH-TO-RUST OPTIMIZED!)
        let t_ws = std::time::Instant::now();
        let collection_ids: Vec<u32> = collection_pairs.iter().map(|(_, coll_id)| *coll_id).collect();
        let unique_collections: Vec<u32> = {
            let mut set: std::collections::HashSet<u32> = collection_ids.iter().cloned().collect();
            let mut vec: Vec<u32> = set.drain().collect();
            vec.sort();
            vec
        };

        // Get workspaces for each collection
        let mut conn = self.pool.get().await?;
        let mut ws_pipe = redis::pipe();
        let mut ws_key = String::with_capacity(50);
        for coll_id in &unique_collections {
            ws_key.clear();
            ws_key.push_str("set:collection2workspace:");
            ws_key.push_str(tenant);
            ws_key.push(':');
            ws_key.push_str(&coll_id.to_string());
            ws_pipe.smembers(&ws_key);
        }
        let ws_results: Vec<Vec<u32>> = ws_pipe.query_async(&mut *conn).await?;

        // Build all workspace IDs we need to check
        let mut all_workspace_ids = Vec::new();
        for ws_ids in &ws_results {
            for ws_id in ws_ids {
                all_workspace_ids.push(*ws_id);
            }
        }

        if all_workspace_ids.is_empty() {
            return Ok((direct, validated_pairs));
        }

        // Get unique workspaces and chunks
        let unique_ws: std::collections::HashSet<u32> = all_workspace_ids.iter().cloned().collect();
        let mut ws_chunks = std::collections::HashSet::new();
        for ws_id in &unique_ws {
            let (chunk, _) = BitmapKeys::chunk_and_offset(*ws_id);
            ws_chunks.insert(chunk);
        }

        // Fetch workspace bitmaps for all groups (1 RTT)
        let mut bitmap_pipe = redis::pipe();
        for chunk in &ws_chunks {
            for group_id in group_ids {
                let key = BitmapKeys::bitmap("group", "workspace", tenant, *group_id, *chunk);
                bitmap_pipe.get(&key);
            }
        }
        let ws_bitmaps: Vec<Option<Vec<u8>>> = bitmap_pipe.query_async(&mut *conn).await?;

        // Build map: (group_id, chunk) → bitmap
        let mut ws_bitmap_map = std::collections::HashMap::new();
        let ws_chunks_vec: Vec<u32> = ws_chunks.iter().cloned().collect();
        let mut idx = 0;
        for chunk in &ws_chunks_vec {
            for group_id in group_ids {
                if let Some(bitmap) = &ws_bitmaps[idx] {
                    ws_bitmap_map.insert((*group_id, *chunk), bitmap.clone());
                }
                idx += 1;
            }
        }

        // Check in-memory (0 RTT!)
        for ws_id in &all_workspace_ids {
            let (chunk, offset) = BitmapKeys::chunk_and_offset(*ws_id);
            for group_id in group_ids {
                if let Some(bitmap) = ws_bitmap_map.get(&(*group_id, chunk)) {
                    if check_bit(bitmap, offset) {
                        validated_pairs.push((*group_id, *ws_id, "workspace"));
                    }
                }
            }
        }
        info!("  ⏱ Workspace cascade (fetch-to-rust): {:?} - {} pairs", t_ws.elapsed(),
              validated_pairs.iter().filter(|(_, _, t)| *t == "workspace").count());

        // Cascading: Workspace portfolios (FETCH-TO-RUST OPTIMIZED!)
        let t_pf = std::time::Instant::now();
        let unique_workspaces: Vec<u32> = unique_ws.iter().cloned().collect();

        // Get portfolios for each workspace
        let mut pf_pipe = redis::pipe();
        let mut pf_key = String::with_capacity(50);
        for ws_id in &unique_workspaces {
            pf_key.clear();
            pf_key.push_str("set:workspace2portfolio:");
            pf_key.push_str(tenant);
            pf_key.push(':');
            pf_key.push_str(&ws_id.to_string());
            pf_pipe.smembers(&pf_key);
        }
        let pf_results: Vec<Vec<u32>> = pf_pipe.query_async(&mut *conn).await?;

        // Build all portfolio IDs
        let mut all_portfolio_ids = Vec::new();
        for pf_ids in &pf_results {
            for pf_id in pf_ids {
                all_portfolio_ids.push(*pf_id);
            }
        }

        if all_portfolio_ids.is_empty() {
            return Ok((direct, validated_pairs));
        }

        // Get unique portfolios and chunks
        let unique_pf: std::collections::HashSet<u32> = all_portfolio_ids.iter().cloned().collect();
        let mut pf_chunks = std::collections::HashSet::new();
        for pf_id in &unique_pf {
            let (chunk, _) = BitmapKeys::chunk_and_offset(*pf_id);
            pf_chunks.insert(chunk);
        }

        // Fetch portfolio bitmaps (1 RTT)
        let mut pf_bitmap_pipe = redis::pipe();
        for chunk in &pf_chunks {
            for group_id in group_ids {
                let key = BitmapKeys::bitmap("group", "portfolio", tenant, *group_id, *chunk);
                pf_bitmap_pipe.get(&key);
            }
        }
        let pf_bitmaps: Vec<Option<Vec<u8>>> = pf_bitmap_pipe.query_async(&mut *conn).await?;

        // Build map
        let mut pf_bitmap_map = std::collections::HashMap::new();
        let pf_chunks_vec: Vec<u32> = pf_chunks.iter().cloned().collect();
        let mut idx2 = 0;
        for chunk in &pf_chunks_vec {
            for group_id in group_ids {
                if let Some(bitmap) = &pf_bitmaps[idx2] {
                    pf_bitmap_map.insert((*group_id, *chunk), bitmap.clone());
                }
                idx2 += 1;
            }
        }

        // Check in-memory
        for pf_id in &all_portfolio_ids {
            let (chunk, offset) = BitmapKeys::chunk_and_offset(*pf_id);
            for group_id in group_ids {
                if let Some(bitmap) = pf_bitmap_map.get(&(*group_id, chunk)) {
                    if check_bit(bitmap, offset) {
                        validated_pairs.push((*group_id, *pf_id, "portfolio"));
                    }
                }
            }
        }
        info!("  ⏱ Portfolio cascade (fetch-to-rust): {:?} - {} pairs", t_pf.elapsed(),
              validated_pairs.iter().filter(|(_, _, t)| *t == "portfolio").count());

        Ok((direct, validated_pairs))
    }

    /// Expand collection resource
    async fn expand_collection_resource(
        &self,
        tenant: &str,
        collection_id: u32,
        group_ids: &[u32],
    ) -> Result<(Vec<Entity>, Vec<(u32, u32, &'static str)>)> {
        let direct = Vec::new();
        let mut validated_pairs = Vec::new();

        // Workspaces (ALREADY VALIDATED!)
        let ws_pairs = self.find_matched_resources(tenant, "collection", collection_id, "workspace", group_ids).await?;
        for (group_id, ws_id) in &ws_pairs {
            validated_pairs.push((*group_id, *ws_id, "workspace"));
        }

        // Portfolios (ALREADY VALIDATED!)
        let workspace_ids: std::collections::HashSet<u32> = ws_pairs.iter().map(|(_, ws_id)| *ws_id).collect();
        for ws_id in workspace_ids {
            let pf_pairs = self.find_matched_resources(tenant, "workspace", ws_id, "portfolio", group_ids).await?;
            for (group_id, pf_id) in pf_pairs {
                validated_pairs.push((group_id, pf_id, "portfolio"));
            }
        }

        Ok((direct, validated_pairs))
    }

    /// Expand workspace resource
    async fn expand_workspace_resource(
        &self,
        tenant: &str,
        workspace_id: u32,
        group_ids: &[u32],
    ) -> Result<(Vec<Entity>, Vec<(u32, u32, &'static str)>)> {
        let direct = Vec::new();
        let mut validated_pairs = Vec::new();

        // Portfolios (ALREADY VALIDATED!)
        let pf_pairs = self.find_matched_resources(tenant, "workspace", workspace_id, "portfolio", group_ids).await?;
        for (group_id, pf_id) in pf_pairs {
            validated_pairs.push((group_id, pf_id, "portfolio"));
        }

        Ok((direct, validated_pairs))
    }

    /// Handle SET-based containment relationships (collection→workspace, workspace→portfolio)
    /// BATCHED version: takes multiple from_ids and pipelines all operations
    async fn find_matched_resources_set_containment_batch(
        &self,
        tenant: &str,
        from_type: &str,
        from_ids: &[u32],
        to_type: &str,
        group_ids: &[u32],
    ) -> Result<Vec<(u32, u32)>> {

        if from_ids.is_empty() {
            return Ok(vec![]);
        }

        let mut conn = self.pool.get().await?;

        // Step 1: Pipeline - Get all resource IDs (1 RTT)
        let mut smembers_pipe = redis::pipe();
        for from_id in from_ids {
            let set_key = format!("set:{}2{}:{}:{}", from_type, to_type, tenant, from_id);
            smembers_pipe.smembers(&set_key);
        }
        let all_resources: Vec<Vec<u32>> = smembers_pipe.query_async(&mut *conn).await?;

        // Build list of all (resource_id, group_id) combinations to check
        let mut checks = Vec::new();
        for resource_ids in all_resources {
            for resource_id in resource_ids {
                for group_id in group_ids {
                    checks.push((resource_id, *group_id));
                }
            }
        }

        if checks.is_empty() {
            return Ok(vec![]);
        }

        // Step 2: Pipeline - Check all grants (1 RTT)
        let mut getbit_pipe = redis::pipe();
        for (resource_id, group_id) in &checks {
            let (chunk, offset) = BitmapKeys::chunk_and_offset(*resource_id);
            let grant_key = BitmapKeys::bitmap("group", to_type, tenant, *group_id, chunk);
            getbit_pipe.getbit(&grant_key, offset as usize);
        }
        let results: Vec<bool> = getbit_pipe.query_async(&mut *conn).await?;

        // Step 3: Build pairs from results
        let mut pairs = Vec::new();
        for ((resource_id, group_id), has_grant) in checks.iter().zip(results) {
            if has_grant {
                pairs.push((*group_id, *resource_id));
            }
        }

        info!("Found {} matched pairs (SET containment batch: {}→{})", pairs.len(), from_type, to_type);

        Ok(pairs)
    }

    /// Handle SET-based containment relationships (collection→workspace, workspace→portfolio)
    /// Single from_id version (delegates to batch)
    async fn find_matched_resources_set_containment(
        &self,
        tenant: &str,
        from_type: &str,
        from_id: u32,
        to_type: &str,
        group_ids: &[u32],
    ) -> Result<Vec<(u32, u32)>> {
        self.find_matched_resources_set_containment_batch(
            tenant,
            from_type,
            &[from_id],
            to_type,
            group_ids
        ).await
    }

    /// Check if a grant exists between principal and scope
    async fn check_grant_exists(
        &self,
        tenant: &str,
        principal: &Entity,
        scope: &Entity,
    ) -> Result<bool> {
        let mut conn = self.pool.get().await?;

        let (chunk, offset) = BitmapKeys::chunk_and_offset(scope.id);
        let key = BitmapKeys::bitmap(&principal.entity_type, &scope.entity_type, tenant, principal.id, chunk);

        let bit: bool = conn.getbit(&key, offset as usize).await?;

        Ok(bit)
    }

    /// Find matched resources using intersection + aggregate filter (PIPELINED!)
    /// Returns pairs of (group_id, resource_id) - we already validated these during intersection!
    pub async fn find_matched_resources(
        &self,
        tenant: &str,
        from_type: &str,
        from_id: u32,
        to_type: &str,
        group_ids: &[u32],
    ) -> Result<Vec<(u32, u32)>> {
        // Check if this is a SET-based containment relationship (low cardinality)
        let is_set_containment = matches!(
            (from_type, to_type),
            ("collection", "workspace") | ("workspace", "portfolio")
        );

        if is_set_containment {
            // Handle SET + Bitmap intersection (collection→workspace, workspace→portfolio)
            return self.find_matched_resources_set_containment(tenant, from_type, from_id, to_type, group_ids).await;
        }

        // Check feature flag for fetch-to-rust optimization
        let use_fetch_to_rust = env::var("USE_FETCH_TO_RUST")
            .unwrap_or_else(|_| "false".to_string())
            .parse::<bool>()
            .unwrap_or(false);

        if use_fetch_to_rust {
            info!("Using FETCH-TO-RUST optimization");
            return self.find_matched_resources_fetch_to_rust(tenant, from_type, from_id, to_type, group_ids).await;
        }

        // Standard bitmap-based intersection (grid→collection, group→X)
        let mut conn = self.pool.get().await?;

        let resource_idx = BitmapKeys::index(from_type, to_type, tenant, from_id);
        let resource_chunks: Vec<u32> = conn.smembers(&resource_idx).await?;

        if resource_chunks.is_empty() {
            return Ok(vec![]);
        }

        // Step 1: Pipeline - Load all aggregate indexes (1 RTT)
        let mut agg_pipe = redis::pipe();
        for chunk in &resource_chunks {
            let agg_idx_key = BitmapKeys::aggregate_index("group", to_type, tenant, *chunk);
            agg_pipe.smembers(&agg_idx_key);
        }
        let agg_results: Vec<Vec<u32>> = agg_pipe.query_async(&mut *conn).await?;

        // Build list of (chunk, group) combinations to check
        let mut operations = Vec::new();
        for (i, chunk) in resource_chunks.iter().enumerate() {
            let relevant_groups = &agg_results[i];
            let groups_to_check: Vec<u32> = relevant_groups
                .iter()
                .filter(|gid| group_ids.contains(gid))
                .cloned()
                .collect();

            for group_id in groups_to_check {
                operations.push((*chunk, group_id));
            }
        }

        if operations.is_empty() {
            return Ok(vec![]);
        }

        info!("Checking {} group-chunk combinations (pipelined)", operations.len());

        // Step 2: Pipeline - All BITOP AND + BITCOUNT (1 RTT)
        let mut bitop_pipe = redis::pipe();
        for (chunk, group_id) in &operations {
            let resource_key = BitmapKeys::bitmap(from_type, to_type, tenant, from_id, *chunk);
            let group_key = BitmapKeys::bitmap("group", to_type, tenant, *group_id, *chunk);
            let temp_key = format!("tmp:{}:{}:c{}", from_id, group_id, chunk);

            bitop_pipe.cmd("BITOP").arg("AND").arg(&temp_key).arg(&resource_key).arg(&group_key).ignore();
            bitop_pipe.cmd("BITCOUNT").arg(&temp_key);
        }
        let counts: Vec<i32> = bitop_pipe.query_async(&mut *conn).await?;

        // Step 3: Extract IDs for matches and build pairs (group_id, resource_id)
        let mut all_pairs = Vec::new();
        let mut temp_keys_to_clean = Vec::new();

        for ((chunk, group_id), count) in operations.iter().zip(counts) {
            if count > 0 {
                let temp_key = format!("tmp:{}:{}:c{}", from_id, group_id, chunk);

                // Extract IDs using Lua
                let script = redis::Script::new(super::lua_scripts::GET_SET_BITS_SCRIPT);
                let ids: Vec<u32> = script
                    .key(&temp_key)
                    .arg(*chunk)
                    .arg(100000)
                    .invoke_async(&mut *conn)
                    .await?;

                // Create pairs: (group_id, resource_id)
                // We already validated these during BITOP AND!
                for resource_id in ids {
                    all_pairs.push((*group_id, resource_id));
                }
                temp_keys_to_clean.push(temp_key);
            }
        }

        // Step 4: Pipeline - Cleanup (1 RTT)
        if !temp_keys_to_clean.is_empty() {
            let mut del_pipe = redis::pipe();
            for temp_key in &temp_keys_to_clean {
                del_pipe.del(temp_key).ignore();
            }
            del_pipe.query_async::<_, ()>(&mut *conn).await?;
        }

        // Dedupe pairs
        all_pairs.sort();
        all_pairs.dedup();

        info!("Found {} matched pairs (group, {})", all_pairs.len(), to_type);

        Ok(all_pairs)
    }

    /// EXPERIMENTAL: Fetch-to-Rust optimization
    /// Fetch all bitmaps and process intersections in Rust (parallel!)
    /// Reduces Lua overhead and enables parallelization
    #[instrument(skip(self, group_ids), fields(tenant, from_type, from_id, to_type, num_groups = group_ids.len()))]
    async fn find_matched_resources_fetch_to_rust(
        &self,
        tenant: &str,
        from_type: &str,
        from_id: u32,
        to_type: &str,
        group_ids: &[u32],
    ) -> Result<Vec<(u32, u32)>> {
        let fn_start = std::time::Instant::now();

        let t_conn = std::time::Instant::now();
        let mut conn = self.pool.get().await?;
        debug!("get_connection={:?}", t_conn.elapsed());

        let t_idx = std::time::Instant::now();
        let resource_idx = BitmapKeys::index(from_type, to_type, tenant, from_id);
        let resource_chunks: Vec<u32> = conn.smembers(&resource_idx).await?;
        debug!("get_chunks={:?} chunks={}", t_idx.elapsed(), resource_chunks.len());

        if resource_chunks.is_empty() {
            return Ok(vec![]);
        }

        // Step 1: Pipeline - Load all aggregate indexes (1 RTT)
        let t_agg = std::time::Instant::now();
        let mut agg_pipe = redis::pipe();
        for chunk in &resource_chunks {
            let agg_idx_key = BitmapKeys::aggregate_index("group", to_type, tenant, *chunk);
            agg_pipe.smembers(&agg_idx_key);
        }
        let agg_results: Vec<Vec<u32>> = agg_pipe.query_async(&mut *conn).await?;
        info!("    ⏱ get aggregates: {:?}", t_agg.elapsed());

        // Build list of (chunk, group) combinations to check
        let t_filter = std::time::Instant::now();
        // Optimize: Pre-allocate with estimated capacity
        let estimated_capacity = resource_chunks.len() * group_ids.len().min(10);
        let mut operations = Vec::with_capacity(estimated_capacity);
        for (i, chunk) in resource_chunks.iter().enumerate() {
            let relevant_groups = &agg_results[i];
            // Optimize: Use references, avoid cloning u32s
            for &group_id in relevant_groups.iter().filter(|&&gid| group_ids.contains(&gid)) {
                operations.push((*chunk, group_id));
            }
        }
        info!("    ⏱ filter groups: {:?} - {} operations (from {} agg groups)",
              t_filter.elapsed(), operations.len(), agg_results.iter().map(|v| v.len()).sum::<usize>());

        if operations.is_empty() {
            return Ok(vec![]);
        }

        debug!("fetching {} bitmaps to Rust", operations.len() + resource_chunks.len());

        // Step 2: Fetch all bitmaps via wrapper (deduped, cached, in-flight coalescing)
        let t_keys = std::time::Instant::now();
        // Optimize: Pre-allocate exact capacity
        let mut keys = Vec::with_capacity(resource_chunks.len() + operations.len());

        // Collect resource bitmap keys
        for chunk in &resource_chunks {
            let resource_key = BitmapKeys::bitmap(from_type, to_type, tenant, from_id, *chunk);
            keys.push(resource_key);
        }

        // Collect group bitmap keys
        for (chunk, group_id) in &operations {
            let group_key = BitmapKeys::bitmap("group", to_type, tenant, *group_id, *chunk);
            keys.push(group_key);
        }
        debug!("build_keys={:?}", t_keys.elapsed());

        // Fetch via wrapper (handles caching, deduplication, in-flight coalescing)
        let t_fetch = std::time::Instant::now();
        let bitmap_map = self.wrapper.get_bitmaps(&keys).await?;
        let fetch_elapsed = t_fetch.elapsed();
        let total_bytes: usize = bitmap_map.values().map(|v| v.len()).sum();
        info!("    ⏱ fetch_bitmaps={:?} keys={} bytes={} KB", fetch_elapsed, keys.len(), total_bytes / 1024);

        // Reconstruct as Vec in original order
        let t_reconstruct = std::time::Instant::now();
        let bitmaps: Result<Vec<std::sync::Arc<[u8]>>> = keys.iter()
            .map(|k| {
                bitmap_map.get(k)
                    .ok_or_else(|| anyhow::anyhow!("Missing bitmap for key: {}", k))
                    .map(|v| v.clone())
            })
            .collect();
        let bitmaps = bitmaps?;
        debug!("reconstruct={:?}", t_reconstruct.elapsed());

        // CRITICAL: Release connection NOW before CPU work!
        // Connection was only needed for Redis queries, not CPU processing
        drop(conn);

        // Step 3: Process in Rust - use spawn_blocking for CPU-intensive work
        // This moves bitmap processing to a thread pool, doesn't block async runtime
        let t_spawn = std::time::Instant::now();

        // OPTIMIZATION: Build chunk index HashMap to avoid O(n) linear searches
        let chunk_to_idx: std::collections::HashMap<u32, usize> = resource_chunks
            .iter()
            .enumerate()
            .map(|(idx, chunk)| (*chunk, idx))
            .collect();

        // OPTIMIZATION: Move instead of clone (we don't need these after)
        let resource_bitmaps_count = resource_chunks.len();

        let all_pairs = tokio::task::spawn_blocking(move || {
            let blocking_start = std::time::Instant::now();
            use rayon::prelude::*;

            // Process all operations in PARALLEL using rayon thread pool
            let t_rayon = std::time::Instant::now();
            let pairs: Vec<(u32, u32)> = operations
                .par_iter()
                .enumerate()
                .flat_map(|(op_idx, (chunk, group_id))| {
                    // OPTIMIZED: O(1) HashMap lookup instead of O(n) linear search
                    let resource_bitmap_idx = chunk_to_idx
                        .get(chunk)
                        .expect("Chunk must exist in index");
                    let resource_bitmap = &bitmaps[*resource_bitmap_idx];
                    let group_bitmap = &bitmaps[resource_bitmaps_count + op_idx];

                    // Bitwise AND in Rust (native CPU operation, ~5 microseconds)
                    let result = bitwise_and(resource_bitmap, group_bitmap);

                    // Extract set bits (~50 microseconds)
                    let ids = extract_set_bits(&result, *chunk, 100000);

                    // Return pairs for this group
                    ids.into_iter().map(move |id| (*group_id, id)).collect::<Vec<_>>()
                })
                .collect();
            let rayon_elapsed = t_rayon.elapsed();

            // Dedupe
            let t_dedup = std::time::Instant::now();
            let mut sorted_pairs = pairs;
            sorted_pairs.sort();
            sorted_pairs.dedup();
            let dedup_elapsed = t_dedup.elapsed();

            let blocking_elapsed = blocking_start.elapsed();
            // Can't use tracing in spawn_blocking easily, will log after
            eprintln!("    [spawn_blocking] rayon={:?} dedup={:?} total={:?}", rayon_elapsed, dedup_elapsed, blocking_elapsed);

            sorted_pairs
        })
        .await?;
        info!("    ⏱ spawn_blocking_total={:?}", t_spawn.elapsed());

        info!("    ⏱ find_matched_resources_fetch_to_rust TOTAL={:?} pairs={}", fn_start.elapsed(), all_pairs.len());

        Ok(all_pairs)
    }

    /// Get user's groups (uses SET for efficient sparse lookup)
    async fn get_user_groups(&self, tenant: &str, user_id: u32) -> Result<Vec<u32>> {
        let mut conn = self.pool.get().await?;

        // User→groups stored as SET (not bitmap) for efficiency
        let key = format!("set:user2group:{}:{}", tenant, user_id);
        let groups: Vec<u32> = conn.smembers(&key).await?;

        Ok(groups)
    }
}

// Helper functions
fn extract_type_and_id(srn: &str) -> Result<(&str, u32)> {
    let parts: Vec<&str> = srn.split(':').collect();
    if parts.len() < 2 {
        anyhow::bail!("Invalid SRN: {}", srn);
    }

    // Handle both formats: "grid:r_9001" and "tenant:grid.9001"
    let last_part = parts[parts.len() - 1];

    let entity_type = if last_part.contains('.') {
        // Format: "tenant:type.id"
        parts[parts.len() - 1].split('.').next().unwrap_or(parts[0])
    } else {
        // Format: "type:x_id"
        parts[0]
    };

    let id_str = last_part.split('.').last().unwrap_or(last_part);
    let numeric_str = id_str.trim_start_matches(|c: char| !c.is_numeric());
    let numeric_id = numeric_str
        .parse::<u32>()
        .map_err(|_| anyhow::anyhow!("Failed to parse ID from: {}", srn))?;

    Ok((entity_type, numeric_id))
}
