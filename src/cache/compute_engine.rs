use anyhow::Result;
use deadpool_redis::Pool;
use redis::AsyncCommands;
use tracing::{info, instrument, debug};
use std::env;
use std::collections::{HashMap, HashSet};

use super::keys::BitmapKeys;
use super::bitmap_utils::{bitwise_and, extract_set_bits, check_bit};
use super::resource::{Resource, AnyResource};

/// Generic principal reference - replaces AnyPrincipal enum
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PrincipalRef {
    pub principal_type: crate::PrincipalType,
    pub id: u32,
}

impl PrincipalRef {
    pub fn new(principal_type: crate::PrincipalType, id: u32) -> Self {
        Self { principal_type, id }
    }

    pub fn principal_type_str(&self) -> &'static str {
        self.principal_type.as_str()
    }
}

/// Generic resource reference - replaces hardcoded resource types
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResourceRef {
    pub resource_type: crate::ResourceType,
    pub id: u32,
}

impl ResourceRef {
    pub fn new(resource_type: crate::ResourceType, id: u32) -> Self {
        Self { resource_type, id }
    }

    pub fn resource_type_str(&self) -> &'static str {
        self.resource_type.as_str()
    }
}

// Deprecated: These are kept for backwards compatibility with old code
// Use crate::ResourceType::as_str() instead
const RESOURCE_TYPE_WORKSPACE: &str = "workspace";
const RESOURCE_TYPE_COLLECTION: &str = "collection";
const RESOURCE_TYPE_PORTFOLIO: &str = "portfolio";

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

// Note: Entity replaced with AnyPrincipal and AnyResource traits

impl ComputeEngine {
    pub fn new(pool: Pool) -> Self {
        // Bitmap cache TTL: Default 100ms
        // Short TTL for authorization security - prevents stale permissions
        // Long enough for request coalescing, short enough to avoid security issues
        let cache_ttl_millis = std::env::var("BITMAP_CACHE_TTL_MS")
            .unwrap_or_else(|_| "100".to_string())  // 100ms default
            .parse::<u64>()
            .unwrap_or(100);

        let wrapper = std::sync::Arc::new(super::redis_wrapper::RedisWrapper::new(
            pool.clone(),
            cache_ttl_millis,
        ));

        Self { pool, wrapper }
    }

    /// Get chunk size from environment config
    #[inline]
    fn chunk_size() -> u32 {
        std::env::var("CHUNK_SIZE")
            .unwrap_or_else(|_| "100000".to_string())
            .parse()
            .unwrap_or(100000)
    }

    /// Main entry point: compute all pairs for authorization check
    ///
    /// Simplified API: accepts pre-parsed type enums + IDs instead of SRN strings
    /// SRN parsing happens at the API layer, keeping the core engine generic
    #[instrument(skip(self), fields(tenant, subject_type, subject_id, resource_type, resource_id))]
    pub async fn compute_pairs(
        &self,
        tenant: &str,
        subject_type: crate::PrincipalType,
        subject_id: u32,
        resource_type: crate::ResourceType,
        resource_id: u32,
    ) -> Result<Vec<PairToCheck>> {
        let start = std::time::Instant::now();

        info!("Computing: {:?}:{} on {:?}:{}", subject_type, subject_id, resource_type, resource_id);

        // OPTIMIZATION 1: Reachability table - O(1) fast reject for impossible paths
        let paths = crate::REACHABILITY_TABLE[subject_type as usize][resource_type as usize];

        if !paths.any_path_exists() {
            // FAST REJECT: No possible path from this principal type to this resource type!
            info!("⚡ Fast reject: No paths from {:?} to {:?}", subject_type, resource_type);
            return Ok(vec![]);
        }

        // OPTIMIZATION 2: Combined expansion loading strategy
        // Instead of checking each path type separately (direct_grant, via_expansion, etc.),
        // we determine what to load ONCE and load it efficiently:
        //
        // 1. Start with subject itself (always needed)
        // 2. Load expansions that can help (filtered by aggregate index to avoid loading 100K groups)
        // 3. Later, resource hierarchy walking will find ancestors if via_hierarchy is true
        //
        // This combines all path types into a single efficient pass.

        let step1_start = std::time::Instant::now();
        let mut principal_entities: Vec<PrincipalRef> = vec![];

        // Add the subject itself (no hardcoded types!)
        principal_entities.push(PrincipalRef::new(subject_type, subject_id));

        // Generic principal expansion driven by schema!
        // For each expansion type (e.g., user→group), we:
        // 1. Check if it can help using reachability table
        // 2. If yes, load WITH AGGREGATE FILTERING (only load expansions that have grants on target)
        let expansions = subject_type.expand_to();

        for &(target_type, _relationship) in expansions {
            // Check: Can this target type reach the resource?
            let target_paths = crate::REACHABILITY_TABLE[target_type as usize][resource_type as usize];

            if target_paths.direct_grant || target_paths.via_hierarchy {
                // OPTIMIZATION 3: Aggregate filtering - only load expansions with grants
                // For 100K group case: instead of loading all groups, only load groups
                // that have ANY grant on this resource type (via aggregate index)
                let expansion_start = std::time::Instant::now();
                let expanded_ids = self.get_principal_expansion_filtered(
                    tenant,
                    subject_type,
                    subject_id,
                    target_type,
                    resource_type,
                    resource_id,
                ).await?;
                let expansion_time = expansion_start.elapsed();

                let count = expanded_ids.len();

                // Add to principal entities (completely generic, no hardcoded types!)
                for id in expanded_ids {
                    principal_entities.push(PrincipalRef::new(target_type, id));
                }

                info!("  ⏱ Principal expansion {:?}: {:?} - {} entities", target_type, expansion_time, count);
            } else {
                info!("⚡ Skipped {:?} expansion (can't reach resource)", target_type);
            }
        }

        // Extract IDs by principal type (fully generic - works for any principal types in schema!)
        // Group principals by type for efficient processing
        let mut principals_by_type: std::collections::HashMap<crate::PrincipalType, Vec<u32>> =
            std::collections::HashMap::new();

        for principal in &principal_entities {
            principals_by_type
                .entry(principal.principal_type)
                .or_insert_with(Vec::new)
                .push(principal.id);
        }

        // For backward compatibility, extract group_ids (used by some methods)
        // TODO: Refactor those methods to accept principals_by_type instead
        let group_type = crate::PrincipalType::from_str("group");
        let group_ids: Vec<u32> = group_type
            .and_then(|gt| principals_by_type.get(&gt))
            .map(|v| v.clone())
            .unwrap_or_default();

        info!("⏱ Step 1 (get groups): {:?} - {} principals", step1_start.elapsed(), principal_entities.len());

        // Step 2: Expand resource to scopes and get validated pairs
        let step2_start = std::time::Instant::now();
        // Phase C: Fully generic - NO hardcoded types!
        let (direct_scopes, validated_pairs): (Vec<ResourceRef>, Vec<(u32, &'static str, u32, &'static str, bool)>) = match resource_type {
            crate::ResourceType::Grid => {
                // Grid has complex optimized logic - convert its AnyResource to ResourceRef
                let (any_scopes, pairs) = self.expand_grid_resource(
                    tenant, resource_id, &principal_entities, &group_ids
                ).await?;

                // Convert AnyResource → ResourceRef (NO hardcoded type list!)
                let scopes: Vec<ResourceRef> = any_scopes.iter().map(|any_res| {
                    // Parse type string back to enum (generic!)
                    let res_type = crate::ResourceType::from_str(any_res.resource_type())
                        .expect("Invalid resource type from AnyResource");
                    ResourceRef::new(res_type, any_res.id())
                }).collect();
                (scopes, pairs)
            }
            _ => {
                // All other types use generic schema-driven expansion!
                // Returns ResourceRef directly - no conversion needed!
                self.expand_resource_generic(
                    tenant, resource_type, resource_id, &group_ids
                ).await?
            }
        };

        info!("⏱ Step 2 (expand resource): {:?} - {} direct scopes, {} validated pairs",
              step2_start.elapsed(), direct_scopes.len(), validated_pairs.len());

        // Log what direct scopes we found
        for scope in &direct_scopes {
            info!("  Direct scope to check: {} ({})", scope.resource_type_str(), scope.id);
        }

        // Step 3: Build pairs
        info!("Step 3: Checking direct grants - {} principals × {} scopes = {} checks",
              principal_entities.len(), direct_scopes.len(),
              principal_entities.len() * direct_scopes.len());

        let estimated_pairs = validated_pairs.len() + direct_scopes.len() * principal_entities.len();
        let mut pairs = Vec::with_capacity(estimated_pairs);

        // Direct pairs (is_transitive = false) - PIPELINED for efficiency
        if !direct_scopes.is_empty() && !principal_entities.is_empty() {
            let direct_start = std::time::Instant::now();

            let conn_start = std::time::Instant::now();
            let mut conn = self.pool.get().await?;
            info!("  ⏱ Get connection: {:?}", conn_start.elapsed());

            // Build all checks with calculated chunk/offset
            let build_start = std::time::Instant::now();
            let mut checks = Vec::new();
            for scope in &direct_scopes {
                let (chunk, offset) = BitmapKeys::chunk_and_offset(scope.id);
                for principal in &principal_entities {
                    let key = BitmapKeys::bitmap(
                        principal.principal_type_str(),
                        scope.resource_type_str(),
                        tenant,
                        principal.id,
                        chunk
                    );
                    checks.push((principal, scope, key, offset));
                }
            }
            info!("  ⏱ Build check list: {:?} - {} checks", build_start.elapsed(), checks.len());

            // Pipeline all GETBIT calls
            let pipeline_start = std::time::Instant::now();
            let mut pipe = redis::pipe();
            for (_, _, key, offset) in &checks {
                pipe.getbit(key, *offset as usize);
            }
            let pipeline_build_time = pipeline_start.elapsed();

            let redis_start = std::time::Instant::now();
            let results: Vec<bool> = pipe.query_async(&mut *conn).await?;
            let redis_time = redis_start.elapsed();
            info!("  ⏱ Redis pipelined GETBIT: build={:?} execute={:?} - {} calls",
                  pipeline_build_time, redis_time, checks.len());

            // Build pairs from results
            let process_start = std::time::Instant::now();
            for ((principal, scope, _, _), has_grant) in checks.iter().zip(results) {
                if has_grant {
                    pairs.push(PairToCheck {
                        principal_id: principal.id,
                        principal_type: principal.principal_type_str(),
                        scope_id: scope.id,
                        scope_type: scope.resource_type_str(),
                        is_transitive: false,
                    });
                }
            }
            info!("  ⏱ Process results: {:?} - {} pairs found", process_start.elapsed(), pairs.len());
            info!("  ⏱ Direct grant checking TOTAL: {:?}", direct_start.elapsed());
        }

        // Validated pairs (includes both direct and transitive) - ALREADY VALIDATED during intersection!
        for (principal_id, principal_type, scope_id, scope_type, is_transitive) in validated_pairs {
            pairs.push(PairToCheck {
                principal_id,
                principal_type,
                scope_id,
                scope_type,
                is_transitive,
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

        // Count by type for logging (generic - works for any resource types!)
        let mut counts = std::collections::HashMap::new();
        for pair in &pairs {
            *counts.entry(pair.scope_type).or_insert(0) += 1;
        }

        info!("⏱ TOTAL TIME: {:?} - {} pairs returned (eliminated {} duplicates)",
              start.elapsed(), pairs.len(), before_dedup - pairs.len());

        // Generic breakdown - logs all resource types dynamically
        let breakdown: Vec<String> = counts.iter()
            .map(|(type_name, count)| format!("{}={}", type_name, count))
            .collect();
        info!("  Breakdown: {}", breakdown.join(", "));

        Ok(pairs)
    }

    /// DEPRECATED: Use expand_resource_generic() instead
    /// Expand grid resource (Sources 3-6 direct, 7-12 transitive)
    /// Returns (direct_scopes, validated_pairs)
    /// validated_pairs are (principal_id, principal_type, scope_id, scope_type, is_transitive)
    #[allow(dead_code)]
    #[instrument(skip(self, principals, group_ids), fields(tenant, grid_id, num_principals = principals.len()))]
    async fn expand_grid_resource(
        &self,
        tenant: &str,
        grid_id: u32,
        principals: &[PrincipalRef],
        group_ids: &[u32],
    ) -> Result<(Vec<AnyResource>, Vec<(u32, &'static str, u32, &'static str, bool)>)> {
        let _expand_start = std::time::Instant::now();
        let mut direct = Vec::new();
        let mut validated_pairs = Vec::new();

        // Add the grid itself to check for direct grants
        direct.push(AnyResource::grid(grid_id));

        // Direct: Grid's workspaces - Get ALL workspaces, then validate with aggregate filtering
        let t1 = std::time::Instant::now();

        // Step 1: Get ALL workspace IDs (containment, no filtering by grants)
        let mut conn_ws = self.pool.get().await?;
        let set_key = format!("set:grid2workspace:{}:{}", tenant, grid_id);
        let all_workspace_ids: Vec<u32> = conn_ws.smembers(&set_key).await?;

        // Step 2: Validate ALL principals (user + groups) on these workspaces with aggregate filtering
        let workspace_pairs = self.validate_principals_on_resource_ids(
            tenant,
            principals,
            &all_workspace_ids,
            "workspace"
        ).await?;

        info!("  ⏱ validate workspaces: {:?} - {} pairs (user + groups, {} workspaces)",
              t1.elapsed(), workspace_pairs.len(), all_workspace_ids.len());

        // Add validated pairs (transitive - found via grid→workspace containment)
        for (principal_id, principal_type, ws_id) in &workspace_pairs {
            validated_pairs.push((*principal_id, *principal_type, *ws_id, RESOURCE_TYPE_WORKSPACE, true));
        }

        // Transitive: Collections (ALREADY VALIDATED!)
        // These are transitive because they're found through grid→collection expansion
        // Check ALL principals (user + groups) on collections
        let t3 = std::time::Instant::now();

        // Use fetch-to-rust path with all principals
        let collection_pairs = if env::var("USE_FETCH_TO_RUST").unwrap_or_else(|_| "true".to_string()).parse::<bool>().unwrap_or(true) {
            let pairs = self.find_matched_resources_fetch_to_rust(tenant, "grid", grid_id, "collection", principals).await?;
            info!("  ⏱ find_matched_resources(collection): {:?} - {} pairs (user + groups)", t3.elapsed(), pairs.len());
            pairs
        } else {
            // Fallback: groups only
            let pairs = self.find_matched_resources(tenant, "grid", grid_id, "collection", group_ids).await?;
            info!("  ⏱ find_matched_resources(collection): {:?} - {} pairs (groups only)", t3.elapsed(), pairs.len());
            pairs
        };

        // Add collection pairs as TRANSITIVE (found through grid→collection expansion, not direct grants on grid)
        for (principal_id, principal_type, coll_id) in &collection_pairs {
            validated_pairs.push((*principal_id, *principal_type, *coll_id, RESOURCE_TYPE_COLLECTION, true));
        }

        // Direct: Workspace's portfolios - Get ALL portfolios, then validate with aggregate filtering
        let t2 = std::time::Instant::now();

        // Step 1: Get ALL portfolio IDs from validated workspaces
        let validated_workspace_ids: Vec<u32> = workspace_pairs.iter()
            .map(|(_, _, ws_id)| *ws_id)
            .collect();

        let mut all_portfolio_ids = Vec::new();
        if !validated_workspace_ids.is_empty() {
            let mut conn_pf = self.pool.get().await?;
            let mut pf_pipe = redis::pipe();
            for ws_id in &validated_workspace_ids {
                let set_key = format!("set:workspace2portfolio:{}:{}", tenant, ws_id);
                pf_pipe.smembers(&set_key);
            }
            let pf_results: Vec<Vec<u32>> = pf_pipe.query_async(&mut *conn_pf).await?;
            for pf_ids in pf_results {
                all_portfolio_ids.extend(pf_ids);
            }
        }

        // Step 2: Validate ALL principals on these portfolios with aggregate filtering
        let portfolio_pairs = if !all_portfolio_ids.is_empty() {
            self.validate_principals_on_resource_ids(
                tenant,
                principals,
                &all_portfolio_ids,
                "portfolio"
            ).await?
        } else {
            vec![]
        };

        info!("  ⏱ validate portfolios: {:?} - {} pairs (user + groups, {} portfolios)",
              t2.elapsed(), portfolio_pairs.len(), all_portfolio_ids.len());

        // Add validated pairs (transitive - found via workspace→portfolio containment)
        for (principal_id, principal_type, pf_id) in &portfolio_pairs {
            validated_pairs.push((*principal_id, *principal_type, *pf_id, RESOURCE_TYPE_PORTFOLIO, true));
        }

        // Cascading: Collection workspaces (FETCH-TO-RUST OPTIMIZED!)
        let t_ws = std::time::Instant::now();
        let collection_ids: Vec<u32> = collection_pairs.iter().map(|(_, _, coll_id)| *coll_id).collect();
        let mut conn = self.pool.get().await?;

        let ws_pairs = self.cascade_and_check_grants(
            &mut conn,
            tenant,
            collection_ids,
            "collection",
            "workspace",
            principals
        ).await?;

        // Add cascaded workspace pairs (transitive - found via collection→workspace hierarchy)
        for (principal_id, principal_type, ws_id) in &ws_pairs {
            validated_pairs.push((*principal_id, *principal_type, *ws_id, RESOURCE_TYPE_WORKSPACE, true));
        }

        info!("  ⏱ Workspace cascade (fetch-to-rust): {:?} - {} pairs", t_ws.elapsed(), ws_pairs.len());

        // Cascading: Workspace portfolios (FETCH-TO-RUST OPTIMIZED!)
        let t_pf = std::time::Instant::now();
        let workspace_ids: Vec<u32> = ws_pairs.iter().map(|(_, _, ws_id)| *ws_id).collect();

        let pf_pairs = self.cascade_and_check_grants(
            &mut conn,
            tenant,
            workspace_ids,
            "workspace",
            "portfolio",
            principals
        ).await?;

        // Add cascaded portfolio pairs (transitive - found via workspace→portfolio hierarchy)
        for (principal_id, principal_type, pf_id) in &pf_pairs {
            validated_pairs.push((*principal_id, *principal_type, *pf_id, RESOURCE_TYPE_PORTFOLIO, true));
        }

        info!("  ⏱ Portfolio cascade (fetch-to-rust): {:?} - {} pairs", t_pf.elapsed(), pf_pairs.len());

        Ok((direct, validated_pairs))
    }

    /// Cascade through SET-based containment and check grants
    /// Generic helper for collection→workspace and workspace→portfolio patterns
    async fn cascade_and_check_grants(
        &self,
        conn: &mut deadpool_redis::Connection,
        tenant: &str,
        source_ids: Vec<u32>,
        source_type: &str,
        target_type: &str,
        principals: &[PrincipalRef],
    ) -> Result<Vec<(u32, &'static str, u32)>> {
        // 1. Get unique source IDs
        let unique_sources: Vec<u32> = {
            let mut set: HashSet<u32> = source_ids.iter().cloned().collect();
            let mut vec: Vec<u32> = set.drain().collect();
            vec.sort();
            vec
        };

        // 2. Pipeline SMEMBERS for containment mapping
        let mut pipe = redis::pipe();
        let mut key_buf = String::with_capacity(50);
        for source_id in &unique_sources {
            key_buf.clear();
            key_buf.push_str("set:");
            key_buf.push_str(source_type);
            key_buf.push('2');
            key_buf.push_str(target_type);
            key_buf.push(':');
            key_buf.push_str(tenant);
            key_buf.push(':');
            key_buf.push_str(&source_id.to_string());
            pipe.smembers(&key_buf);
        }
        let results: Vec<Vec<u32>> = pipe.query_async(&mut **conn).await?;

        // 3. Flatten to get all target IDs
        let mut all_target_ids = Vec::new();
        for target_ids in &results {
            for target_id in target_ids {
                all_target_ids.push(*target_id);
            }
        }

        if all_target_ids.is_empty() {
            return Ok(vec![]);
        }

        // 4. Calculate chunks locally (no Redis!)
        let unique_targets: HashSet<u32> = all_target_ids.iter().cloned().collect();
        let mut target_chunks = HashSet::new();
        for target_id in &unique_targets {
            let (chunk, _) = BitmapKeys::chunk_and_offset(*target_id);
            target_chunks.insert(chunk);
        }

        // 5. Fetch bitmaps for those chunks
        let mut bitmap_pipe = redis::pipe();
        for chunk in &target_chunks {
            for principal in principals {
                let key = BitmapKeys::bitmap(
                    principal.principal_type_str(),
                    target_type,
                    tenant,
                    principal.id,
                    *chunk,
                );
                bitmap_pipe.get(&key);
            }
        }
        let bitmaps: Vec<Option<Vec<u8>>> = bitmap_pipe.query_async(&mut **conn).await?;

        // 6. Build bitmap map
        let mut bitmap_map = HashMap::new();
        let chunks_vec: Vec<u32> = target_chunks.iter().cloned().collect();
        let mut idx = 0;
        for chunk in &chunks_vec {
            for principal in principals {
                if let Some(bitmap) = &bitmaps[idx] {
                    let key = (principal.id, principal.principal_type_str(), *chunk);
                    bitmap_map.insert(key, bitmap.clone());
                }
                idx += 1;
            }
        }

        // 7. Check bits in-memory
        let mut pairs = Vec::new();
        for target_id in &all_target_ids {
            let (chunk, offset) = BitmapKeys::chunk_and_offset(*target_id);
            for principal in principals {
                let key = (principal.id, principal.principal_type_str(), chunk);
                if let Some(bitmap) = bitmap_map.get(&key) {
                    if check_bit(bitmap, offset) {
                        pairs.push((principal.id, principal.principal_type_str(), *target_id));
                    }
                }
            }
        }

        Ok(pairs)
    }

    /// DEPRECATED: Use expand_resource_generic() instead
    #[allow(dead_code)]
    async fn expand_collection_resource(
        &self,
        tenant: &str,
        collection_id: u32,
        group_ids: &[u32],
    ) -> Result<(Vec<AnyResource>, Vec<(u32, &'static str, u32, &'static str, bool)>)> {
        let direct = Vec::new();
        let mut validated_pairs = Vec::new();

        // Workspaces (ALREADY VALIDATED!)
        let ws_pairs = self.find_matched_resources(tenant, "collection", collection_id, "workspace", group_ids).await?;
        for (group_id, _, ws_id) in &ws_pairs {
            validated_pairs.push((*group_id, "group", *ws_id, RESOURCE_TYPE_WORKSPACE, true));
        }

        // Portfolios (ALREADY VALIDATED!)
        let workspace_ids: std::collections::HashSet<u32> = ws_pairs.iter().map(|(_, _, ws_id)| *ws_id).collect();
        for ws_id in workspace_ids {
            let pf_pairs = self.find_matched_resources(tenant, "workspace", ws_id, "portfolio", group_ids).await?;
            for (group_id, _, pf_id) in pf_pairs {
                validated_pairs.push((group_id, "group", pf_id, RESOURCE_TYPE_PORTFOLIO, true));
            }
        }

        Ok((direct, validated_pairs))
    }

    /// DEPRECATED: Use expand_resource_generic() instead
    #[allow(dead_code)]
    async fn expand_workspace_resource(
        &self,
        tenant: &str,
        workspace_id: u32,
        group_ids: &[u32],
    ) -> Result<(Vec<AnyResource>, Vec<(u32, &'static str, u32, &'static str, bool)>)> {
        let direct = Vec::new();
        let mut validated_pairs = Vec::new();

        // Portfolios (ALREADY VALIDATED!)
        let pf_pairs = self.find_matched_resources(tenant, "workspace", workspace_id, "portfolio", group_ids).await?;
        for (group_id, _, pf_id) in pf_pairs {
            validated_pairs.push((group_id, "group", pf_id, RESOURCE_TYPE_PORTFOLIO, true));
        }

        Ok((direct, validated_pairs))
    }

    /// Generic resource expansion using schema-driven hierarchy
    /// Walks up the resource hierarchy and validates grants at each level
    /// Works for ANY resource type defined in schema.yaml - no hardcoded domain knowledge!
    #[instrument(skip(self, group_ids), fields(tenant, resource_id, num_groups = group_ids.len()))]
    async fn expand_resource_generic(
        &self,
        tenant: &str,
        resource_type: crate::ResourceType,
        resource_id: u32,
        group_ids: &[u32],
    ) -> Result<(Vec<ResourceRef>, Vec<(u32, &'static str, u32, &'static str, bool)>)> {
        let mut direct = Vec::new();
        let mut validated_pairs = Vec::new();

        // Add the resource itself for direct grant checking
        direct.push(ResourceRef::new(resource_type, resource_id));

        // Get the hierarchy from generated code
        let hierarchy = resource_type.parent_types();

        if hierarchy.is_empty() {
            // Leaf node - no parents to expand to
            return Ok((direct, validated_pairs));
        }

        // Convert group_ids to principals for validation
        // TODO: This assumes all IDs are groups - should accept principal type as parameter
        let group_type = crate::PrincipalType::from_str("group")
            .ok_or_else(|| anyhow::anyhow!("Group type not defined in schema"))?;
        let principals: Vec<PrincipalRef> = group_ids.iter()
            .map(|&id| PrincipalRef::new(group_type, id))
            .collect();

        // Walk up the hierarchy level by level
        let mut current_ids = vec![resource_id];
        let mut current_type = resource_type;

        // Keep walking until we reach a leaf node (no more parents)
        loop {
            let current_type_str = current_type.as_str();

            // Get the hierarchy for the CURRENT type
            let hierarchy = current_type.parent_types();

            if hierarchy.is_empty() {
                break;
            }

            // Process the first parent type (assume single parent for now)
            let (parent_type, _relationship) = hierarchy[0];
            let parent_type_str = parent_type.as_str();

            // Step 1: Get ALL parent IDs (via containment, no grant filtering yet)
            let mut all_parent_ids = Vec::new();
            let mut conn = self.pool.get().await?;
            for &from_id in &current_ids {
                let set_key = format!("set:{}2{}:{}:{}", current_type_str, parent_type_str, tenant, from_id);
                let parent_ids: Vec<u32> = conn.smembers(&set_key).await?;
                all_parent_ids.extend(parent_ids);
            }
            drop(conn);

            if all_parent_ids.is_empty() {
                break;
            }

            // Step 2: Check which parents have grants (with aggregate filtering)
            let parent_pairs = self.validate_principals_on_resource_ids(
                tenant,
                &principals,
                &all_parent_ids,
                parent_type_str
            ).await?;

            // Step 3: Add validated pairs (transitive - found via hierarchy traversal)
            for (principal_id, principal_type, parent_id) in &parent_pairs {
                validated_pairs.push((*principal_id, *principal_type, *parent_id, parent_type_str, true));
            }

            // Step 4: Continue walking from ALL parents (not just those with grants!)
            current_ids = all_parent_ids.into_iter().collect::<std::collections::HashSet<_>>().into_iter().collect();
            current_type = parent_type;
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
    ) -> Result<Vec<(u32, &'static str, u32)>> {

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
                pairs.push((*group_id, "group", *resource_id));
            }
        }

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
    ) -> Result<Vec<(u32, &'static str, u32)>> {
        self.find_matched_resources_set_containment_batch(
            tenant,
            from_type,
            &[from_id],
            to_type,
            group_ids
        ).await
    }

    /// Check if a grant exists between principal and scope
    // check_grant_exists removed - now using pipelined approach in direct grant checking (lines 120-158)

    /// Find matched resources using intersection + aggregate filter (PIPELINED!)
    /// Returns pairs of (group_id, resource_id) - we already validated these during intersection!
    pub async fn find_matched_resources(
        &self,
        tenant: &str,
        from_type: &str,
        from_id: u32,
        to_type: &str,
        group_ids: &[u32],
    ) -> Result<Vec<(u32, &'static str, u32)>> {
        // Returns: (principal_id, principal_type, resource_id)

        // Determine storage strategy from schema (generic!)
        let from_type_enum = crate::ResourceType::from_str(from_type)
            .ok_or_else(|| anyhow::anyhow!("Unknown resource type: {}", from_type))?;
        let to_type_enum = crate::ResourceType::from_str(to_type)
            .ok_or_else(|| anyhow::anyhow!("Unknown resource type: {}", to_type))?;

        // Look up the relationship between these types
        let relationship = crate::lookup_resource_to_resource(from_type_enum, to_type_enum)
            .ok_or_else(|| anyhow::anyhow!("No relationship from {} to {}", from_type, to_type))?;

        // Check if this is a SET-based containment relationship (low cardinality)
        let is_set_containment = matches!(relationship.storage_strategy(), crate::StorageStrategy::Set);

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
            // Convert group_ids to principals
            // TODO: This assumes all IDs are groups - should accept principal type as parameter
            let group_type = crate::PrincipalType::from_str("group")
                .ok_or_else(|| anyhow::anyhow!("Group type not defined in schema"))?;
            let principals: Vec<PrincipalRef> = group_ids.iter()
                .map(|&id| PrincipalRef::new(group_type, id))
                .collect();
            return self.find_matched_resources_fetch_to_rust(tenant, from_type, from_id, to_type, &principals).await;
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
                    .arg(Self::chunk_size())
                    .invoke_async(&mut *conn)
                    .await?;

                // Create pairs: (group_id, "group", resource_id)
                // We already validated these during BITOP AND!
                for resource_id in ids {
                    all_pairs.push((*group_id, "group", resource_id));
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

    /// Fetch-to-Rust optimization with support for mixed principals (user + groups)
    /// Fetch all bitmaps and process intersections in Rust (parallel!)
    #[instrument(skip(self, principals), fields(tenant, from_type, from_id, to_type, num_principals = principals.len()))]
    async fn find_matched_resources_fetch_to_rust(
        &self,
        tenant: &str,
        from_type: &str,
        from_id: u32,
        to_type: &str,
        principals: &[PrincipalRef],
    ) -> Result<Vec<(u32, &'static str, u32)>> {
        // Returns: (principal_id, principal_type, resource_id)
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

        // Step 1: Pipeline - Load aggregate indexes for BOTH user and group (1 RTT)
        // Aggregates tell us which principals have ANY grants in each chunk
        let t_agg = std::time::Instant::now();
        let user_type = crate::PrincipalType::from_str("user");
        let group_type = crate::PrincipalType::from_str("group");

        let has_users = user_type.map_or(false, |ut| principals.iter().any(|p| p.principal_type == ut));
        let has_groups = group_type.map_or(false, |gt| principals.iter().any(|p| p.principal_type == gt));

        let mut agg_pipe = redis::pipe();
        for chunk in &resource_chunks {
            if has_users {
                let user_agg_key = BitmapKeys::aggregate_index("user", to_type, tenant, *chunk);
                agg_pipe.smembers(&user_agg_key);
            }
            if has_groups {
                let group_agg_key = BitmapKeys::aggregate_index("group", to_type, tenant, *chunk);
                agg_pipe.smembers(&group_agg_key);
            }
        }
        let agg_results_flat: Vec<Vec<u32>> = agg_pipe.query_async(&mut *conn).await?;

        // Split results back into user/group aggregates
        let mut agg_results_user = Vec::new();
        let mut agg_results_group = Vec::new();
        let mut flat_idx = 0;
        for _chunk in &resource_chunks {
            if has_users {
                agg_results_user.push(agg_results_flat[flat_idx].clone());
                flat_idx += 1;
            }
            if has_groups {
                agg_results_group.push(agg_results_flat[flat_idx].clone());
                flat_idx += 1;
            }
        }
        info!("    ⏱ get aggregates: {:?} (user: {}, group: {})", t_agg.elapsed(), has_users, has_groups);

        // Group principals by type (generic!)
        let user_ids: Vec<u32> = principals.iter()
            .filter(|p| user_type.map_or(false, |ut| p.principal_type == ut))
            .map(|p| p.id)
            .collect();

        let group_ids_local: Vec<u32> = principals.iter()
            .filter(|p| group_type.map_or(false, |gt| p.principal_type == gt))
            .map(|p| p.id)
            .collect();

        // Build list of (chunk, principal) combinations to check
        let t_filter = std::time::Instant::now();
        let mut operations: Vec<(u32, PrincipalRef)> = Vec::new();

        for (i, chunk) in resource_chunks.iter().enumerate() {
            // Filter users using user aggregate (only fetch bitmaps if they have grants in this chunk)
            if has_users {
                let relevant_users = &agg_results_user[i];
                let ut = user_type.unwrap();
                for &user_id in user_ids.iter().filter(|&&uid| relevant_users.contains(&uid)) {
                    operations.push((*chunk, PrincipalRef::new(ut, user_id)));
                }
            }

            // Filter groups using group aggregate (only fetch bitmaps if they have grants in this chunk)
            if has_groups {
                let relevant_groups = &agg_results_group[i];
                let gt = group_type.unwrap();
                for &group_id in group_ids_local.iter().filter(|&&gid| relevant_groups.contains(&gid)) {
                    operations.push((*chunk, PrincipalRef::new(gt, group_id)));
                }
            }
        }

        let agg_total: usize = agg_results_user.iter().map(|v| v.len()).sum::<usize>()
            + agg_results_group.iter().map(|v| v.len()).sum::<usize>();
        info!("    ⏱ filter principals: {:?} - {} operations ({} users, {} groups, {} agg_total)",
              t_filter.elapsed(), operations.len(), user_ids.len(), group_ids_local.len(), agg_total);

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

        // Collect principal bitmap keys (user + groups)
        for (chunk, principal) in &operations {
            let principal_key = BitmapKeys::bitmap(
                principal.principal_type_str(),
                to_type,
                tenant,
                principal.id,
                *chunk,
            );
            keys.push(principal_key);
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
        let bitmaps: Vec<std::sync::Arc<[u8]>> = bitmaps?;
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
        let chunk_size = Self::chunk_size();

        let all_pairs = tokio::task::spawn_blocking(move || {
            let blocking_start = std::time::Instant::now();
            use rayon::prelude::*;

            // Process all operations in PARALLEL using rayon thread pool
            // OPTIMIZATION: Collect into HashSet for automatic deduplication
            let t_rayon = std::time::Instant::now();
            let pairs: HashSet<(u32, &'static str, u32)> = operations
                .par_iter()
                .enumerate()
                .flat_map(|(op_idx, (chunk, principal))| {
                    // OPTIMIZED: O(1) HashMap lookup instead of O(n) linear search
                    let resource_bitmap_idx = chunk_to_idx
                        .get(chunk)
                        .expect("Chunk must exist in index");
                    let resource_bitmap = &bitmaps[*resource_bitmap_idx];
                    let principal_bitmap = &bitmaps[resource_bitmaps_count + op_idx];

                    // Bitwise AND in Rust (native CPU operation, ~5 microseconds)
                    let result = bitwise_and(resource_bitmap, principal_bitmap);

                    // Extract set bits (~50 microseconds)
                    let ids = extract_set_bits(&result, *chunk, chunk_size);

                    // Return pairs for this principal (with type!)
                    let principal_id = principal.id;
                    let principal_type = principal.principal_type_str();
                    ids.into_iter().map(move |id| (principal_id, principal_type, id)).collect::<Vec<_>>()
                })
                .collect();  // Collects into HashSet - automatic dedup!
            let rayon_elapsed = t_rayon.elapsed();

            // Convert HashSet to Vec (already deduplicated!)
            let t_dedup = std::time::Instant::now();
            let sorted_pairs: Vec<_> = pairs.into_iter().collect();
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
    /// Generic principal expansion - works for any principal type expansion defined in schema
    async fn get_principal_expansion(
        &self,
        tenant: &str,
        from_type: crate::PrincipalType,
        from_id: u32,
        to_type: crate::PrincipalType,
    ) -> Result<Vec<u32>> {
        let mut conn = self.pool.get().await?;

        // Look up the relationship between these principal types
        let relationship = crate::lookup_principal_to_principal(from_type, to_type)
            .ok_or_else(|| anyhow::anyhow!("No expansion relationship from {:?} to {:?}", from_type, to_type))?;

        // Use storage strategy from schema
        let expanded_ids = match relationship.storage_strategy() {
            crate::StorageStrategy::Set => {
                // SET-based storage (e.g., user→group)
                let key = format!("set:{}2{}:{}:{}",
                    from_type.as_str(), to_type.as_str(), tenant, from_id);
                conn.smembers(&key).await?
            }
            crate::StorageStrategy::Bitmap => {
                // BITMAP-based storage (for high cardinality)
                // Get chunks where relationships exist
                let idx_key = format!("idx:{}2{}:{}:{}",
                    from_type.as_str(), to_type.as_str(), tenant, from_id);
                let chunks: Vec<u32> = conn.smembers(&idx_key).await?;

                // Fetch bitmaps and extract set bits
                let mut ids = Vec::new();
                for chunk in chunks {
                    let bitmap_key = BitmapKeys::bitmap(
                        from_type.as_str(), to_type.as_str(), tenant, from_id, chunk
                    );
                    if let Some(bitmap) = conn.get::<_, Option<Vec<u8>>>(&bitmap_key).await? {
                        // Extract all set bits in this chunk
                        let chunk_size = Self::chunk_size();
                        for byte_idx in 0..bitmap.len() {
                            let byte = bitmap[byte_idx];
                            if byte != 0 {
                                for bit in 0..8 {
                                    if (byte & (1 << bit)) != 0 {
                                        let id = chunk * chunk_size + (byte_idx as u32 * 8) + bit;
                                        ids.push(id);
                                    }
                                }
                            }
                        }
                    }
                }
                ids
            }
        };

        Ok(expanded_ids)
    }

    /// Get principal expansion WITH AGGREGATE FILTERING
    /// This is the key optimization for the 100K group problem:
    /// Instead of loading ALL expansions then filtering, we use Redis SINTER
    /// to do the intersection at the database layer!
    ///
    /// Strategy:
    /// 1. Get aggregate index: which principals have grants on target resource?
    /// 2. Use Redis SINTER to find: user's expansions ∩ principals_with_grants
    /// 3. This avoids loading 100K groups into memory - Redis does the filtering!
    ///
    /// This reduces 100K groups → maybe 5-10 groups that actually matter.
    async fn get_principal_expansion_filtered(
        &self,
        tenant: &str,
        from_type: crate::PrincipalType,
        from_id: u32,
        to_type: crate::PrincipalType,
        target_resource_type: crate::ResourceType,
        target_resource_id: u32,
    ) -> Result<Vec<u32>> {
        let fn_start = std::time::Instant::now();

        let conn_start = std::time::Instant::now();
        let mut conn = self.pool.get().await?;
        debug!("    ⏱ get_connection: {:?}", conn_start.elapsed());

        // Look up the relationship to check if it uses aggregates
        let relationship = crate::lookup_principal_to_principal(from_type, to_type)
            .ok_or_else(|| anyhow::anyhow!("No expansion relationship from {:?} to {:?}", from_type, to_type))?;

        // Check if the target relationship (to_type → resource) uses aggregates
        let grant_relationship = crate::lookup_principal_to_resource(to_type, target_resource_type);
        let uses_aggregates = grant_relationship.map_or(false, |r| r.uses_aggregates());

        // If no aggregates or SET storage, just load all (they're small anyway)
        if !uses_aggregates || matches!(relationship.storage_strategy(), crate::StorageStrategy::Set) {
            return self.get_principal_expansion(tenant, from_type, from_id, to_type).await;
        }

        // OPTIMIZATION: Use Redis SINTER to filter at database layer!
        info!("🎯 Using Redis SINTER for aggregate filtering");

        // Determine which chunk(s) the target resource is in
        let chunk_size = Self::chunk_size();
        let target_chunk = target_resource_id / chunk_size;

        // Build key for expansion set (e.g., "set:user2group:tenant123:user456")
        let expansion_key = match relationship.storage_strategy() {
            crate::StorageStrategy::Set => {
                format!("set:{}2{}:{}:{}",
                    from_type.as_str(), to_type.as_str(), tenant, from_id)
            }
            crate::StorageStrategy::Bitmap => {
                // For bitmap, we'd need to materialize into a temp SET first
                // Fall back to load-then-filter for bitmap expansions
                info!("⚠️ Bitmap expansion storage not optimized for SINTER, using load-then-filter");
                let all_ids = self.get_principal_expansion(tenant, from_type, from_id, to_type).await?;

                let agg_key = BitmapKeys::aggregate_index(
                    to_type.as_str(),
                    target_resource_type.as_str(),
                    tenant,
                    target_chunk,
                );
                let principals_with_grants: Vec<u32> = conn.smembers(&agg_key).await?;

                if principals_with_grants.is_empty() {
                    return Ok(all_ids);
                }

                let grants_set: std::collections::HashSet<u32> = principals_with_grants.into_iter().collect();
                return Ok(all_ids.into_iter().filter(|id| grants_set.contains(id)).collect());
            }
        };

        // Build key for aggregate index (principals with grants in target chunk)
        let agg_key = BitmapKeys::aggregate_index(
            to_type.as_str(),
            target_resource_type.as_str(),
            tenant,
            target_chunk,
        );

        // Use Redis SINTER to compute intersection at database layer!
        // This avoids loading 100K IDs into memory - Redis does the work!
        let sinter_start = std::time::Instant::now();
        let filtered: Vec<u32> = redis::cmd("SINTER")
            .arg(&expansion_key)
            .arg(&agg_key)
            .query_async(&mut *conn)
            .await?;
        let sinter_time = sinter_start.elapsed();

        info!("    ⏱ Redis SINTER: {:?} - {} expansions with grants", sinter_time, filtered.len());
        debug!("    ⏱ get_principal_expansion_filtered TOTAL: {:?}", fn_start.elapsed());

        Ok(filtered)
    }

    /// Validate principals on specific resource IDs using aggregate filtering
    /// This is for SET-based containment (grid→workspace, workspace→portfolio)
    /// Takes resource IDs directly, calculates chunks, then uses aggregate filtering
    async fn validate_principals_on_resource_ids(
        &self,
        tenant: &str,
        principals: &[PrincipalRef],
        resource_ids: &[u32],
        resource_type: &str,
    ) -> Result<Vec<(u32, &'static str, u32)>> {
        if resource_ids.is_empty() || principals.is_empty() {
            return Ok(vec![]);
        }

        let mut conn = self.pool.get().await?;

        // Step 1: Calculate which chunks these resources are in
        let mut resource_chunks = HashSet::new();
        for &resource_id in resource_ids {
            let (chunk, _) = BitmapKeys::chunk_and_offset(resource_id);
            resource_chunks.insert(chunk);
        }
        let chunks_vec: Vec<u32> = resource_chunks.into_iter().collect();

        // Step 2: Fetch aggregates for those chunks (which principals have grants?)
        // Generic: check which principal types we have (no hardcoded User/Group!)
        let user_type = crate::PrincipalType::from_str("user");
        let group_type = crate::PrincipalType::from_str("group");

        let has_users = user_type.map_or(false, |ut| principals.iter().any(|p| p.principal_type == ut));
        let has_groups = group_type.map_or(false, |gt| principals.iter().any(|p| p.principal_type == gt));

        let mut agg_pipe = redis::pipe();
        for chunk in &chunks_vec {
            if has_users {
                let user_agg_key = BitmapKeys::aggregate_index("user", resource_type, tenant, *chunk);
                agg_pipe.smembers(&user_agg_key);
            }
            if has_groups {
                let group_agg_key = BitmapKeys::aggregate_index("group", resource_type, tenant, *chunk);
                agg_pipe.smembers(&group_agg_key);
            }
        }
        let agg_results_flat: Vec<Vec<u32>> = agg_pipe.query_async(&mut *conn).await?;

        // Split results back into user/group aggregates
        let mut agg_results_user = Vec::new();
        let mut agg_results_group = Vec::new();
        let mut flat_idx = 0;
        for _chunk in &chunks_vec {
            if has_users {
                agg_results_user.push(agg_results_flat[flat_idx].clone());
                flat_idx += 1;
            }
            if has_groups {
                agg_results_group.push(agg_results_flat[flat_idx].clone());
                flat_idx += 1;
            }
        }

        // Step 3: Filter principals by aggregate (completely generic!)
        let user_ids: Vec<u32> = principals.iter()
            .filter(|p| user_type.map_or(false, |ut| p.principal_type == ut))
            .map(|p| p.id)
            .collect();

        let group_ids: Vec<u32> = principals.iter()
            .filter(|p| group_type.map_or(false, |gt| p.principal_type == gt))
            .map(|p| p.id)
            .collect();

        let mut operations: Vec<(u32, PrincipalRef)> = Vec::new();
        for (i, chunk) in chunks_vec.iter().enumerate() {
            // Filter users using user aggregate
            if has_users {
                let relevant_users = &agg_results_user[i];
                let ut = user_type.unwrap();
                for &user_id in user_ids.iter().filter(|&&uid| relevant_users.contains(&uid)) {
                    operations.push((*chunk, PrincipalRef::new(ut, user_id)));
                }
            }

            // Filter groups using group aggregate
            if has_groups {
                let relevant_groups = &agg_results_group[i];
                let gt = group_type.unwrap();
                for &group_id in group_ids.iter().filter(|&&gid| relevant_groups.contains(&gid)) {
                    operations.push((*chunk, PrincipalRef::new(gt, group_id)));
                }
            }
        }

        if operations.is_empty() {
            return Ok(vec![]);
        }

        // Step 4: Fetch only filtered bitmaps
        let mut bitmap_pipe = redis::pipe();
        for (chunk, principal) in &operations {
            let key = BitmapKeys::bitmap(
                principal.principal_type_str(),
                resource_type,
                tenant,
                principal.id,
                *chunk,
            );
            bitmap_pipe.get(&key);
        }
        let bitmaps: Vec<Option<Vec<u8>>> = bitmap_pipe.query_async(&mut *conn).await?;

        // Step 5: Build bitmap map
        let mut bitmap_map = HashMap::new();
        for (i, (chunk, principal)) in operations.iter().enumerate() {
            if let Some(bitmap) = &bitmaps[i] {
                let key = (principal.id, principal.principal_type_str(), *chunk);
                bitmap_map.insert(key, bitmap.clone());
            }
        }

        // Step 6: Check bits for specific resource IDs
        let mut pairs = Vec::new();
        for &resource_id in resource_ids {
            let (chunk, offset) = BitmapKeys::chunk_and_offset(resource_id);
            for principal in principals {
                let key = (principal.id, principal.principal_type_str(), chunk);
                if let Some(bitmap) = bitmap_map.get(&key) {
                    if check_bit(bitmap, offset) {
                        pairs.push((principal.id, principal.principal_type_str(), resource_id));
                    }
                }
            }
        }

        Ok(pairs)
    }
}
