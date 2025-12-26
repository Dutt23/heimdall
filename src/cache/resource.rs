/// Resource trait - represents entities that can be granted access to
use super::keys::BitmapKeys;

/// Common trait for all resources (Grid, Collection, Workspace, Portfolio)
pub trait Resource {
    fn id(&self) -> u32;
    fn resource_type(&self) -> &'static str;

    /// Generate chunk index key (which chunks contain resources of this type in a parent)
    fn chunk_index_key(&self, tenant: &str, parent_type: &str, parent_id: u32) -> String {
        BitmapKeys::index(parent_type, self.resource_type(), tenant, parent_id)
    }
}

/// Grid resource
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Grid {
    pub id: u32,
}

impl Grid {
    pub fn new(id: u32) -> Self {
        Self { id }
    }

    // Grid-specific methods
    // e.g., pub async fn get_collections(&self) -> Vec<Collection>
}

impl Resource for Grid {
    fn id(&self) -> u32 {
        self.id
    }

    fn resource_type(&self) -> &'static str {
        "grid"
    }
}

/// Collection resource
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Collection {
    pub id: u32,
}

impl Collection {
    pub fn new(id: u32) -> Self {
        Self { id }
    }

    /// Generate containment key (collection → workspace)
    pub fn workspace_containment_key(&self, tenant: &str) -> String {
        format!("set:collection2workspace:{}:{}", tenant, self.id)
    }
}

impl Resource for Collection {
    fn id(&self) -> u32 {
        self.id
    }

    fn resource_type(&self) -> &'static str {
        "collection"
    }
}

/// Workspace resource
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Workspace {
    pub id: u32,
}

impl Workspace {
    pub fn new(id: u32) -> Self {
        Self { id }
    }

    /// Generate containment key (workspace → portfolio)
    pub fn portfolio_containment_key(&self, tenant: &str) -> String {
        format!("set:workspace2portfolio:{}:{}", tenant, self.id)
    }
}

impl Resource for Workspace {
    fn id(&self) -> u32 {
        self.id
    }

    fn resource_type(&self) -> &'static str {
        "workspace"
    }
}

/// Portfolio resource
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Portfolio {
    pub id: u32,
}

impl Portfolio {
    pub fn new(id: u32) -> Self {
        Self { id }
    }
}

impl Resource for Portfolio {
    fn id(&self) -> u32 {
        self.id
    }

    fn resource_type(&self) -> &'static str {
        "portfolio"
    }
}

/// Type-erased resource for heterogeneous collections
#[derive(Debug, Clone, Copy)]
pub enum AnyResource {
    Grid(Grid),
    Collection(Collection),
    Workspace(Workspace),
    Portfolio(Portfolio),
}

impl AnyResource {
    pub fn grid(id: u32) -> Self {
        AnyResource::Grid(Grid::new(id))
    }

    pub fn collection(id: u32) -> Self {
        AnyResource::Collection(Collection::new(id))
    }

    pub fn workspace(id: u32) -> Self {
        AnyResource::Workspace(Workspace::new(id))
    }

    pub fn portfolio(id: u32) -> Self {
        AnyResource::Portfolio(Portfolio::new(id))
    }
}

impl Resource for AnyResource {
    fn id(&self) -> u32 {
        match self {
            AnyResource::Grid(r) => r.id(),
            AnyResource::Collection(r) => r.id(),
            AnyResource::Workspace(r) => r.id(),
            AnyResource::Portfolio(r) => r.id(),
        }
    }

    fn resource_type(&self) -> &'static str {
        match self {
            AnyResource::Grid(r) => r.resource_type(),
            AnyResource::Collection(r) => r.resource_type(),
            AnyResource::Workspace(r) => r.resource_type(),
            AnyResource::Portfolio(r) => r.resource_type(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_grid() {
        let grid = Grid::new(9001);
        assert_eq!(grid.id(), 9001);
        assert_eq!(grid.resource_type(), "grid");
    }

    #[test]
    fn test_collection() {
        let coll = Collection::new(100000);
        assert_eq!(coll.id(), 100000);
        assert_eq!(coll.resource_type(), "collection");
        assert_eq!(
            coll.workspace_containment_key("123"),
            "set:collection2workspace:123:100000"
        );
    }

    #[test]
    fn test_workspace() {
        let ws = Workspace::new(1);
        assert_eq!(ws.id(), 1);
        assert_eq!(ws.resource_type(), "workspace");
        assert_eq!(
            ws.portfolio_containment_key("123"),
            "set:workspace2portfolio:123:1"
        );
    }

    #[test]
    fn test_any_resource() {
        let grid = AnyResource::grid(9001);
        let coll = AnyResource::collection(100000);

        assert_eq!(grid.id(), 9001);
        assert_eq!(grid.resource_type(), "grid");
        assert_eq!(coll.id(), 100000);
        assert_eq!(coll.resource_type(), "collection");
    }
}

