use redis::Pipeline;

use super::keys::BitmapKeys;

/// Entity information (type, ID, chunk, offset)
pub struct EntityInfo {
    pub entity_type: String,
    pub id: u32,
    pub chunk: u32,
    pub offset: u32,
}

/// Relationship context
pub struct RelationshipContext<'a> {
    pub tenant: &'a str,
    pub subject: EntityInfo,
    pub resource: EntityInfo,
}

/// Generic trait for any relationship type (Send required for async)
pub trait Relationship: Send {
    /// Queue add commands to pipeline
    fn queue_add(&self, pipe: &mut Pipeline, ctx: &RelationshipContext);

    /// Queue remove commands to pipeline
    fn queue_remove(&self, pipe: &mut Pipeline, ctx: &RelationshipContext);
}

/// Membership relationship (user→group)
/// Uses SET for low cardinality (users typically in 10-100 groups)
pub struct MembershipRelationship;

impl Relationship for MembershipRelationship {
    fn queue_add(&self, pipe: &mut Pipeline, ctx: &RelationshipContext) {
        // Use SET instead of bitmap (more efficient for sparse data)
        let key = format!(
            "set:{}2{}:{}:{}",
            ctx.subject.entity_type, ctx.resource.entity_type, ctx.tenant, ctx.subject.id
        );
        pipe.sadd(key, ctx.resource.id);
    }

    fn queue_remove(&self, pipe: &mut Pipeline, ctx: &RelationshipContext) {
        let key = format!(
            "set:{}2{}:{}:{}",
            ctx.subject.entity_type, ctx.resource.entity_type, ctx.tenant, ctx.subject.id
        );
        pipe.srem(key, ctx.resource.id);
    }
}

/// Containment relationship (grid→collection, bidirectional)
/// Uses BITMAP for high cardinality (grid typically in 1000+ collections)
pub struct ContainmentRelationship;

/// Low-cardinality containment (collection→workspace, workspace→portfolio)
/// Uses SET for low cardinality (typically 1-5 members)
pub struct SetContainmentRelationship;

impl Relationship for SetContainmentRelationship {
    fn queue_add(&self, pipe: &mut Pipeline, ctx: &RelationshipContext) {
        // Forward: subject → resource
        let fwd_key = format!(
            "set:{}2{}:{}:{}",
            ctx.subject.entity_type, ctx.resource.entity_type, ctx.tenant, ctx.subject.id
        );
        pipe.sadd(&fwd_key, ctx.resource.id);

        // Reverse: resource → subject
        let rev_key = format!(
            "set:{}2{}:{}:{}",
            ctx.resource.entity_type, ctx.subject.entity_type, ctx.tenant, ctx.resource.id
        );
        pipe.sadd(&rev_key, ctx.subject.id);
    }

    fn queue_remove(&self, pipe: &mut Pipeline, ctx: &RelationshipContext) {
        // Remove forward
        let fwd_key = format!(
            "set:{}2{}:{}:{}",
            ctx.subject.entity_type, ctx.resource.entity_type, ctx.tenant, ctx.subject.id
        );
        pipe.srem(&fwd_key, ctx.resource.id);

        // Remove reverse
        let rev_key = format!(
            "set:{}2{}:{}:{}",
            ctx.resource.entity_type, ctx.subject.entity_type, ctx.tenant, ctx.resource.id
        );
        pipe.srem(&rev_key, ctx.subject.id);
    }
}

impl Relationship for ContainmentRelationship {
    fn queue_add(&self, pipe: &mut Pipeline, ctx: &RelationshipContext) {
        // Forward
        let fwd_key = BitmapKeys::bitmap(
            &ctx.subject.entity_type, &ctx.resource.entity_type, ctx.tenant,
            ctx.subject.id, ctx.resource.chunk
        );
        pipe.setbit(&fwd_key, ctx.resource.offset as usize, true);

        let fwd_idx = BitmapKeys::index(
            &ctx.subject.entity_type, &ctx.resource.entity_type, ctx.tenant, ctx.subject.id
        );
        pipe.sadd(&fwd_idx, ctx.resource.chunk);

        // Reverse
        let rev_key = BitmapKeys::bitmap(
            &ctx.resource.entity_type, &ctx.subject.entity_type, ctx.tenant,
            ctx.resource.id, ctx.subject.chunk
        );
        pipe.setbit(&rev_key, ctx.subject.offset as usize, true);

        let rev_idx = BitmapKeys::index(
            &ctx.resource.entity_type, &ctx.subject.entity_type, ctx.tenant, ctx.resource.id
        );
        pipe.sadd(&rev_idx, ctx.subject.chunk);
    }

    fn queue_remove(&self, pipe: &mut Pipeline, ctx: &RelationshipContext) {
        let fwd_key = BitmapKeys::bitmap(
            &ctx.subject.entity_type, &ctx.resource.entity_type, ctx.tenant,
            ctx.subject.id, ctx.resource.chunk
        );
        pipe.setbit(&fwd_key, ctx.resource.offset as usize, false);

        let rev_key = BitmapKeys::bitmap(
            &ctx.resource.entity_type, &ctx.subject.entity_type, ctx.tenant,
            ctx.resource.id, ctx.subject.chunk
        );
        pipe.setbit(&rev_key, ctx.subject.offset as usize, false);
    }
}

/// Grant relationship (group→collection, BIDIRECTIONAL with aggregate filters)
pub struct GrantRelationship;

impl Relationship for GrantRelationship {
    fn queue_add(&self, pipe: &mut Pipeline, ctx: &RelationshipContext) {
        // === Forward: subject → resource ===

        // 1. Per-subject bitmap: which resources does subject have grants on?
        let fwd_key = BitmapKeys::bitmap(
            &ctx.subject.entity_type, &ctx.resource.entity_type, ctx.tenant,
            ctx.subject.id, ctx.resource.chunk
        );
        pipe.setbit(&fwd_key, ctx.resource.offset as usize, true);

        let fwd_idx = BitmapKeys::index(
            &ctx.subject.entity_type, &ctx.resource.entity_type, ctx.tenant, ctx.subject.id
        );
        pipe.sadd(&fwd_idx, ctx.resource.chunk);

        // 2. Aggregate index: which subjects have grants in this resource chunk?
        let fwd_agg_idx = BitmapKeys::aggregate_index(
            &ctx.subject.entity_type, &ctx.resource.entity_type, ctx.tenant, ctx.resource.chunk
        );
        pipe.sadd(&fwd_agg_idx, ctx.subject.id);

        // === Reverse: resource → subject (for reverse queries) ===

        // 3. Per-resource bitmap: which subjects have grants on this resource?
        let rev_key = BitmapKeys::bitmap(
            &ctx.resource.entity_type, &ctx.subject.entity_type, ctx.tenant,
            ctx.resource.id, ctx.subject.chunk
        );
        pipe.setbit(&rev_key, ctx.subject.offset as usize, true);

        let rev_idx = BitmapKeys::index(
            &ctx.resource.entity_type, &ctx.subject.entity_type, ctx.tenant, ctx.resource.id
        );
        pipe.sadd(&rev_idx, ctx.subject.chunk);

        // 4. Aggregate index (reverse): which resources have grants in this subject chunk?
        let rev_agg_idx = BitmapKeys::aggregate_index(
            &ctx.resource.entity_type, &ctx.subject.entity_type, ctx.tenant, ctx.subject.chunk
        );
        pipe.sadd(&rev_agg_idx, ctx.resource.id);
    }

    fn queue_remove(&self, pipe: &mut Pipeline, ctx: &RelationshipContext) {
        // Clear forward
        let fwd_key = BitmapKeys::bitmap(
            &ctx.subject.entity_type, &ctx.resource.entity_type, ctx.tenant,
            ctx.subject.id, ctx.resource.chunk
        );
        pipe.setbit(&fwd_key, ctx.resource.offset as usize, false);

        // Clear reverse
        let rev_key = BitmapKeys::bitmap(
            &ctx.resource.entity_type, &ctx.subject.entity_type, ctx.tenant,
            ctx.resource.id, ctx.subject.chunk
        );
        pipe.setbit(&rev_key, ctx.subject.offset as usize, false);

        // TODO: Check if should remove from aggregates
        // For now, leave aggregate (over-inclusive is safe for correctness)
    }
}

/// Factory to get the right relationship handler
/// Handles high-fanout relationships with appropriate bidirectional + aggregate strategies
// Static instances to avoid heap allocation
static MEMBERSHIP: MembershipRelationship = MembershipRelationship;
static GRANT: GrantRelationship = GrantRelationship;
static CONTAINMENT: ContainmentRelationship = ContainmentRelationship;
static SET_CONTAINMENT: SetContainmentRelationship = SetContainmentRelationship;

pub fn get_relationship_handler(subject_type: &str, resource_type: &str) -> &'static dyn Relationship {
    // Try to determine relationship type from schema (generic approach!)

    // First, try Principal → Principal (e.g., user → group)
    if let (Some(subj_type), Some(res_type)) = (
        crate::PrincipalType::from_str(subject_type),
        crate::PrincipalType::from_str(resource_type)
    ) {
        if let Some(rel_type) = crate::lookup_principal_to_principal(subj_type, res_type) {
            return match rel_type.storage_strategy() {
                crate::StorageStrategy::Set => &MEMBERSHIP,
                crate::StorageStrategy::Bitmap => &CONTAINMENT,
            };
        }
    }

    // Try Principal → Resource (e.g., group → folder)
    if let (Some(principal_type), Some(resource_type_enum)) = (
        crate::PrincipalType::from_str(subject_type),
        crate::ResourceType::from_str(resource_type)
    ) {
        if let Some(rel_type) = crate::lookup_principal_to_resource(principal_type, resource_type_enum) {
            // Grants relationship - always uses BITMAP for aggregate filters
            return &GRANT;
        }
    }

    // Try Resource → Resource (e.g., flow → folder)
    if let (Some(subj_type), Some(res_type)) = (
        crate::ResourceType::from_str(subject_type),
        crate::ResourceType::from_str(resource_type)
    ) {
        if let Some(rel_type) = crate::lookup_resource_to_resource(subj_type, res_type) {
            return match rel_type.storage_strategy() {
                crate::StorageStrategy::Set => &SET_CONTAINMENT,
                crate::StorageStrategy::Bitmap => &CONTAINMENT,
            };
        }
    }

    // Fallback for unknown relationships
    &MEMBERSHIP
}
