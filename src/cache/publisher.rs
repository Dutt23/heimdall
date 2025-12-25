use anyhow::Result;
use deadpool_redis::Pool;
use tracing::info;

use super::bitmap_store::BitmapStore;

/// Publisher service for updating cache from events
/// Listens to: PSA Table, Group Service, ResourceHierarchy Table
pub struct Publisher {
    bitmap_store: BitmapStore,
}

impl Publisher {
    pub fn new(pool: Pool) -> Self {
        Self {
            bitmap_store: BitmapStore::new(pool),
        }
    }

    // === Membership Events (from Group Service) ===

    /// User added to group
    pub async fn on_user_added_to_group(
        &self,
        tenant: &str,
        user_srn: &str,
        group_srn: &str,
    ) -> Result<()> {
        info!("Event: User added to group: {} → {}", user_srn, group_srn);
        self.bitmap_store.add(tenant, user_srn, group_srn).await
    }

    /// User removed from group
    pub async fn on_user_removed_from_group(
        &self,
        tenant: &str,
        user_srn: &str,
        group_srn: &str,
    ) -> Result<()> {
        info!("Event: User removed from group: {} → {}", user_srn, group_srn);
        self.bitmap_store.remove(tenant, user_srn, group_srn).await
    }

    // === Grant Events (from PSA Table Streams) ===

    /// Grant created (group on collection/workspace/portfolio)
    pub async fn on_grant_created(
        &self,
        tenant: &str,
        principal_srn: &str,  // Must be group
        resource_srn: &str,   // collection/workspace/portfolio
    ) -> Result<()> {
        // Validate it's a group grant (we only cache these)
        if !principal_srn.starts_with("group:") {
            info!("Skipping user grant (not cached): {} → {}", principal_srn, resource_srn);
            return Ok(());
        }

        info!("Event: Grant created: {} → {}", principal_srn, resource_srn);
        self.bitmap_store.add(tenant, principal_srn, resource_srn).await
    }

    /// Grant revoked
    pub async fn on_grant_revoked(
        &self,
        tenant: &str,
        principal_srn: &str,
        resource_srn: &str,
    ) -> Result<()> {
        if !principal_srn.starts_with("group:") {
            return Ok(());
        }

        info!("Event: Grant revoked: {} → {}", principal_srn, resource_srn);
        self.bitmap_store.remove(tenant, principal_srn, resource_srn).await
    }

    // === Containment Events (from PSA Table - grid in collection) ===

    /// Grid added to collection
    pub async fn on_grid_added_to_collection(
        &self,
        tenant: &str,
        grid_srn: &str,
        collection_srn: &str,
    ) -> Result<()> {
        info!("Event: Grid added to collection: {} → {}", grid_srn, collection_srn);
        self.bitmap_store.add(tenant, grid_srn, collection_srn).await
    }

    /// Grid removed from collection
    pub async fn on_grid_removed_from_collection(
        &self,
        tenant: &str,
        grid_srn: &str,
        collection_srn: &str,
    ) -> Result<()> {
        info!("Event: Grid removed from collection: {} → {}", grid_srn, collection_srn);
        self.bitmap_store.remove(tenant, grid_srn, collection_srn).await
    }

    // === Hierarchy Events (from ResourceHierarchy Table) ===

    /// Workspace added to portfolio
    pub async fn on_workspace_added_to_portfolio(
        &self,
        tenant: &str,
        workspace_srn: &str,
        portfolio_srn: &str,
    ) -> Result<()> {
        info!("Event: Workspace added to portfolio: {} → {}", workspace_srn, portfolio_srn);
        self.bitmap_store.add(tenant, workspace_srn, portfolio_srn).await
    }

    /// Workspace removed from portfolio
    pub async fn on_workspace_removed_from_portfolio(
        &self,
        tenant: &str,
        workspace_srn: &str,
        portfolio_srn: &str,
    ) -> Result<()> {
        info!("Event: Workspace removed from portfolio: {} → {}", workspace_srn, portfolio_srn);
        self.bitmap_store.remove(tenant, workspace_srn, portfolio_srn).await
    }

    // === Batch Operations (for seeding) ===

    /// Bulk insert (for testing/seeding)
    pub async fn bulk_insert(
        &self,
        tenant: &str,
        relationships: Vec<(String, String)>,  // Vec<(subject_srn, resource_srn)>
    ) -> Result<usize> {
        let mut count = 0;
        for (subject, resource) in relationships {
            self.bitmap_store.add(tenant, &subject, &resource).await?;
            count += 1;
        }
        info!("Bulk inserted {} relationships", count);
        Ok(count)
    }
}
