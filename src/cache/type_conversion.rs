use crate::{PrincipalType, ResourceType};

/// Parse a principal type string to the corresponding enum variant
pub fn parse_principal_type(s: &str) -> Option<PrincipalType> {
    PrincipalType::from_str(s)
}

/// Parse a resource type string to the corresponding enum variant
pub fn parse_resource_type(s: &str) -> Option<ResourceType> {
    ResourceType::from_str(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_principal_type_valid() {
        assert_eq!(parse_principal_type("user"), Some(PrincipalType::User));
        assert_eq!(parse_principal_type("group"), Some(PrincipalType::Group));
    }

    #[test]
    fn test_parse_principal_type_invalid() {
        assert_eq!(parse_principal_type("unknown"), None);
        assert_eq!(parse_principal_type(""), None);
        assert_eq!(parse_principal_type("USER"), None); // case sensitive
    }

    #[test]
    fn test_parse_resource_type_valid() {
        assert_eq!(parse_resource_type("grid"), Some(ResourceType::Grid));
        assert_eq!(parse_resource_type("collection"), Some(ResourceType::Collection));
        assert_eq!(parse_resource_type("workspace"), Some(ResourceType::Workspace));
        assert_eq!(parse_resource_type("portfolio"), Some(ResourceType::Portfolio));
    }

    #[test]
    fn test_parse_resource_type_aliases() {
        // "dashboard" is an alias for "grid" in the schema
        assert_eq!(parse_resource_type("dashboard"), Some(ResourceType::Grid));
    }

    #[test]
    fn test_parse_resource_type_invalid() {
        assert_eq!(parse_resource_type("unknown"), None);
        assert_eq!(parse_resource_type(""), None);
        assert_eq!(parse_resource_type("GRID"), None); // case sensitive
    }
}
