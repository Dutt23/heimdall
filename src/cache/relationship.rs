use redis::Pipeline;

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
        let fwd_key = format!(
            "bm:{}2{}:{}:{}:c{}",
            ctx.subject.entity_type, ctx.resource.entity_type, ctx.tenant, ctx.subject.id, ctx.resource.chunk
        );
        pipe.setbit(&fwd_key, ctx.resource.offset as usize, true);
        pipe.sadd(
            format!("idx:{}2{}:{}:{}", ctx.subject.entity_type, ctx.resource.entity_type, ctx.tenant, ctx.subject.id),
            ctx.resource.chunk,
        );

        // Reverse
        let rev_key = format!(
            "bm:{}2{}:{}:{}:c{}",
            ctx.resource.entity_type, ctx.subject.entity_type, ctx.tenant, ctx.resource.id, ctx.subject.chunk
        );
        pipe.setbit(&rev_key, ctx.subject.offset as usize, true);
        pipe.sadd(
            format!("idx:{}2{}:{}:{}", ctx.resource.entity_type, ctx.subject.entity_type, ctx.tenant, ctx.resource.id),
            ctx.subject.chunk,
        );
    }

    fn queue_remove(&self, pipe: &mut Pipeline, ctx: &RelationshipContext) {
        let fwd_key = format!(
            "bm:{}2{}:{}:{}:c{}",
            ctx.subject.entity_type, ctx.resource.entity_type, ctx.tenant, ctx.subject.id, ctx.resource.chunk
        );
        pipe.setbit(&fwd_key, ctx.resource.offset as usize, false);

        let rev_key = format!(
            "bm:{}2{}:{}:{}:c{}",
            ctx.resource.entity_type, ctx.subject.entity_type, ctx.tenant, ctx.resource.id, ctx.subject.chunk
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
        let fwd_key = format!(
            "bm:{}2{}:{}:{}:c{}",
            ctx.subject.entity_type, ctx.resource.entity_type, ctx.tenant, ctx.subject.id, ctx.resource.chunk
        );
        pipe.setbit(&fwd_key, ctx.resource.offset as usize, true);
        pipe.sadd(
            format!("idx:{}2{}:{}:{}", ctx.subject.entity_type, ctx.resource.entity_type, ctx.tenant, ctx.subject.id),
            ctx.resource.chunk,
        );

        // 2. Aggregate filter (forward): which subjects have grants in this resource chunk?
        let fwd_agg_key = format!(
            "bm:agg:{}2{}:{}:c{}",
            ctx.subject.entity_type, ctx.resource.entity_type, ctx.tenant, ctx.resource.chunk
        );
        pipe.setbit(&fwd_agg_key, ctx.subject.id as usize, true);

        let fwd_agg_idx = format!(
            "idx:agg:{}2{}:{}:c{}",
            ctx.subject.entity_type, ctx.resource.entity_type, ctx.tenant, ctx.resource.chunk
        );
        pipe.sadd(&fwd_agg_idx, ctx.subject.id);

        // === Reverse: resource → subject (for reverse queries) ===

        // 3. Per-resource bitmap: which subjects have grants on this resource?
        let rev_key = format!(
            "bm:{}2{}:{}:{}:c{}",
            ctx.resource.entity_type, ctx.subject.entity_type, ctx.tenant, ctx.resource.id, ctx.subject.chunk
        );
        pipe.setbit(&rev_key, ctx.subject.offset as usize, true);
        pipe.sadd(
            format!("idx:{}2{}:{}:{}", ctx.resource.entity_type, ctx.subject.entity_type, ctx.tenant, ctx.resource.id),
            ctx.subject.chunk,
        );

        // 4. Aggregate filter (reverse): which resources have grants in this subject chunk?
        let rev_agg_key = format!(
            "bm:agg:{}2{}:{}:c{}",
            ctx.resource.entity_type, ctx.subject.entity_type, ctx.tenant, ctx.subject.chunk
        );
        pipe.setbit(&rev_agg_key, ctx.resource.id as usize, true);

        let rev_agg_idx = format!(
            "idx:agg:{}2{}:{}:c{}",
            ctx.resource.entity_type, ctx.subject.entity_type, ctx.tenant, ctx.subject.chunk
        );
        pipe.sadd(&rev_agg_idx, ctx.resource.id);
    }

    fn queue_remove(&self, pipe: &mut Pipeline, ctx: &RelationshipContext) {
        // Clear forward
        let fwd_key = format!(
            "bm:{}2{}:{}:{}:c{}",
            ctx.subject.entity_type, ctx.resource.entity_type, ctx.tenant, ctx.subject.id, ctx.resource.chunk
        );
        pipe.setbit(&fwd_key, ctx.resource.offset as usize, false);

        // Clear reverse
        let rev_key = format!(
            "bm:{}2{}:{}:{}:c{}",
            ctx.resource.entity_type, ctx.subject.entity_type, ctx.tenant, ctx.resource.id, ctx.subject.chunk
        );
        pipe.setbit(&rev_key, ctx.subject.offset as usize, false);

        // TODO: Check if should remove from aggregates
        // For now, leave aggregate (over-inclusive is safe for correctness)
    }
}

/// Factory to get the right relationship handler
/// Handles high-fanout relationships with appropriate bidirectional + aggregate strategies
pub fn get_relationship_handler(subject_type: &str, resource_type: &str) -> Box<dyn Relationship + Send> {
    match (subject_type, resource_type) {
        // Membership (low cardinality - use SET)
        ("user", "group") => Box::new(MembershipRelationship),

        // High-cardinality containment (use BITMAP for intersection)
        ("grid", "collection") | ("dashboard", "collection") => Box::new(ContainmentRelationship),

        // Low-cardinality containment (use SET)
        ("collection", "workspace") => Box::new(SetContainmentRelationship),
        ("workspace", "portfolio") => Box::new(SetContainmentRelationship),

        // Grants (MUST use BITMAP for aggregate filters!)
        // Both user and group grants work the same way
        ("group", "collection") | ("group", "workspace") | ("group", "portfolio") | ("group", "grid") => Box::new(GrantRelationship),
        ("user", "collection") | ("user", "workspace") | ("user", "portfolio") | ("user", "grid") => Box::new(GrantRelationship),

        _ => {
            // Unsupported relationship type
            Box::new(MembershipRelationship)  // Fallback
        }
    }
}
