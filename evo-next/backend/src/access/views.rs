use serde::Serialize;

use crate::auth::permissions::Permission;
use crate::auth::roles::Role;

#[derive(Serialize)]
pub struct RoleView {
    pub key: &'static str,
    pub label: &'static str,
    pub permissions: Vec<&'static str>,
}

#[derive(Serialize)]
pub struct PermissionView {
    pub key: &'static str,
    pub label: &'static str,
}

#[derive(Serialize)]
pub struct CatalogView {
    pub roles: Vec<RoleView>,
    pub permissions: Vec<PermissionView>,
}

pub fn catalog() -> CatalogView {
    CatalogView {
        roles: Role::ALL
            .iter()
            .map(|r| {
                let mut permissions: Vec<&'static str> =
                    r.permissions().iter().map(|p| p.as_str()).collect();
                permissions.sort_unstable();
                RoleView {
                    key: r.as_str(),
                    label: r.label(),
                    permissions,
                }
            })
            .collect(),
        permissions: Permission::ALL
            .iter()
            .map(|p| PermissionView {
                key: p.as_str(),
                label: p.label(),
            })
            .collect(),
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AssignmentView {
    pub player_id: i32,
    pub name: String,
    pub roles: Vec<&'static str>,
    pub implicit_roles: Vec<&'static str>,
    pub implicit_permissions: Vec<&'static str>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AssignmentPage {
    pub items: Vec<AssignmentView>,
    pub next_cursor: Option<i64>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_is_complete_and_sorted() {
        let c = catalog();
        assert_eq!(c.roles.len(), 3);
        assert_eq!(c.permissions.len(), 8);
        let org = c.roles.iter().find(|r| r.key == "organizer").unwrap();
        assert_eq!(
            org.permissions,
            vec!["patches.manage", "tournaments.manage"]
        );
    }
}
