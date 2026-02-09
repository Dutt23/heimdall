/// Principal trait - represents entities that can have grants (users, groups)
use super::keys::BitmapKeys;

/// Common trait for all principals (User, Group, etc.)
pub trait Principal {
    fn id(&self) -> u32;
    fn principal_type(&self) -> &'static str;

    /// Generate bitmap key for this principal on a resource type
    fn bitmap_key(&self, tenant: &str, resource_type: &str, chunk: u32) -> String {
        BitmapKeys::bitmap(
            self.principal_type(),
            resource_type,
            tenant,
            self.id(),
            chunk,
        )
    }

    /// Generate aggregate index key for this principal type
    fn aggregate_key(tenant: &str, resource_type: &str, chunk: u32) -> String
    where
        Self: Sized;
}

/// User principal
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct User {
    pub id: u32,
}

impl User {
    pub fn new(id: u32) -> Self {
        Self { id }
    }

    // User-specific methods can go here
    // e.g., pub async fn get_groups(&self, store: &Store) -> Vec<Group>
}

impl Principal for User {
    fn id(&self) -> u32 {
        self.id
    }

    fn principal_type(&self) -> &'static str {
        "user"
    }

    fn aggregate_key(tenant: &str, resource_type: &str, chunk: u32) -> String {
        BitmapKeys::aggregate_index("user", resource_type, tenant, chunk)
    }
}

/// Group principal
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Group {
    pub id: u32,
}

impl Group {
    pub fn new(id: u32) -> Self {
        Self { id }
    }

    // Group-specific methods can go here
    // e.g., pub async fn get_members(&self, store: &Store) -> Vec<User>
}

impl Principal for Group {
    fn id(&self) -> u32 {
        self.id
    }

    fn principal_type(&self) -> &'static str {
        "group"
    }

    fn aggregate_key(tenant: &str, resource_type: &str, chunk: u32) -> String {
        BitmapKeys::aggregate_index("group", resource_type, tenant, chunk)
    }
}

/// Type-erased principal for heterogeneous collections
#[derive(Debug, Clone, Copy)]
pub enum AnyPrincipal {
    User(User),
    Group(Group),
}

impl AnyPrincipal {
    pub fn user(id: u32) -> Self {
        AnyPrincipal::User(User::new(id))
    }

    pub fn group(id: u32) -> Self {
        AnyPrincipal::Group(Group::new(id))
    }
}

impl Principal for AnyPrincipal {
    fn id(&self) -> u32 {
        match self {
            AnyPrincipal::User(u) => u.id(),
            AnyPrincipal::Group(g) => g.id(),
        }
    }

    fn principal_type(&self) -> &'static str {
        match self {
            AnyPrincipal::User(u) => u.principal_type(),
            AnyPrincipal::Group(g) => g.principal_type(),
        }
    }

    fn aggregate_key(tenant: &str, resource_type: &str, chunk: u32) -> String {
        // For mixed principals, caller must specify type
        unimplemented!("Use User::aggregate_key or Group::aggregate_key")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_user_keys() {
        let user = User::new(742);
        assert_eq!(user.id(), 742);
        assert_eq!(user.principal_type(), "user");
        assert_eq!(
            user.bitmap_key("123", "collection", 1),
            "bm:user2collection:123:742:c1"
        );
        assert_eq!(
            User::aggregate_key("123", "collection", 1),
            "idx:agg:user2collection:123:c1"
        );
    }

    #[test]
    fn test_group_keys() {
        let group = Group::new(5);
        assert_eq!(group.id(), 5);
        assert_eq!(group.principal_type(), "group");
        assert_eq!(
            group.bitmap_key("123", "collection", 1),
            "bm:group2collection:123:5:c1"
        );
        assert_eq!(
            Group::aggregate_key("123", "collection", 1),
            "idx:agg:group2collection:123:c1"
        );
    }

    #[test]
    fn test_any_principal() {
        let user = AnyPrincipal::user(742);
        let group = AnyPrincipal::group(5);

        assert_eq!(user.id(), 742);
        assert_eq!(user.principal_type(), "user");
        assert_eq!(group.id(), 5);
        assert_eq!(group.principal_type(), "group");
    }
}

