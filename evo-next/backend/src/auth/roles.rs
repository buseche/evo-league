//! Fixed roles, defined in code on purpose: they cannot be edited from the web, so a compromised
//! role manager cannot invent a role with more reach than the ones reviewed here.
use super::permissions::Permission;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Role {
    Admin,
    Moderator,
    Organizer,
}

impl Role {
    pub const ALL: [Role; 3] = [Self::Admin, Self::Moderator, Self::Organizer];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Admin => "admin",
            Self::Moderator => "moderator",
            Self::Organizer => "organizer",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|r| r.as_str() == raw)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Admin => "Administrador",
            Self::Moderator => "Moderador",
            Self::Organizer => "Organizador de torneos",
        }
    }

    pub fn permissions(self) -> &'static [Permission] {
        match self {
            Self::Admin => &Permission::ALL,
            Self::Moderator => &[Permission::PlayersApprove, Permission::PlayersBan],
            Self::Organizer => &[Permission::TournamentsManage, Permission::PatchesManage],
        }
    }
}

/// Flags of the legacy `weblm_admin` table, read-only from the web.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LegacyFlags {
    pub admin_full: bool,
    pub admin_ban: bool,
    pub mod_full: bool,
}

impl LegacyFlags {
    pub fn implicit_roles(self) -> Vec<Role> {
        let mut roles = Vec::new();
        if self.admin_full {
            roles.push(Role::Admin);
        }
        if self.mod_full {
            roles.push(Role::Moderator);
        }
        roles
    }

    /// `admin_ban` grants the ban permission alone; it is deliberately not a role.
    pub fn implicit_permissions(self) -> Vec<Permission> {
        if self.admin_ban {
            vec![Permission::PlayersBan]
        } else {
            Vec::new()
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Effective {
    pub roles: Vec<Role>,
    pub permissions: Vec<Permission>,
}

/// Union of explicit and implicit roles and of everything they grant; both lists come back
/// deduplicated and sorted by key so API output is deterministic.
pub fn effective(explicit: &[Role], legacy: LegacyFlags) -> Effective {
    let mut roles: Vec<Role> = explicit
        .iter()
        .copied()
        .chain(legacy.implicit_roles())
        .collect();
    let mut permissions: Vec<Permission> = roles
        .iter()
        .flat_map(|r| r.permissions().iter().copied())
        .chain(legacy.implicit_permissions())
        .collect();
    roles.sort_by_key(|r| r.as_str());
    roles.dedup();
    permissions.sort_by_key(|p| p.as_str());
    permissions.dedup();
    Effective { roles, permissions }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(e: &Effective) -> (Vec<&'static str>, Vec<&'static str>) {
        (
            e.roles.iter().map(|r| r.as_str()).collect(),
            e.permissions.iter().map(|p| p.as_str()).collect(),
        )
    }

    #[test]
    fn role_keys_labels_and_tables_match_the_contract() {
        assert_eq!(Role::parse("moderator"), Some(Role::Moderator));
        assert_eq!(Role::parse("root"), None);
        assert_eq!(Role::Admin.label(), "Administrador");
        assert_eq!(Role::Moderator.label(), "Moderador");
        assert_eq!(Role::Organizer.label(), "Organizador de torneos");
        assert_eq!(Role::Admin.permissions().len(), Permission::ALL.len());
        assert_eq!(
            Role::Moderator.permissions(),
            &[Permission::PlayersApprove, Permission::PlayersBan]
        );
        assert_eq!(
            Role::Organizer.permissions(),
            &[Permission::TournamentsManage, Permission::PatchesManage]
        );
    }

    #[test]
    fn nothing_yields_nothing() {
        assert_eq!(effective(&[], LegacyFlags::default()), Effective::default());
    }

    #[test]
    fn organizer_gets_tournaments_and_patches_only() {
        let e = effective(&[Role::Organizer], LegacyFlags::default());
        assert_eq!(
            keys(&e),
            (
                vec!["organizer"],
                vec!["patches.manage", "tournaments.manage"]
            )
        );
    }

    #[test]
    fn legacy_admin_full_is_the_admin_role() {
        let flags = LegacyFlags {
            admin_full: true,
            ..Default::default()
        };
        let e = effective(&[], flags);
        assert_eq!(e.roles, vec![Role::Admin]);
        assert_eq!(e.permissions.len(), Permission::ALL.len());
    }

    #[test]
    fn legacy_mod_full_is_the_moderator_role() {
        let flags = LegacyFlags {
            mod_full: true,
            ..Default::default()
        };
        assert_eq!(
            keys(&effective(&[], flags)),
            (vec!["moderator"], vec!["players.approve", "players.ban"])
        );
    }

    #[test]
    fn legacy_admin_ban_is_a_permission_not_a_role() {
        let flags = LegacyFlags {
            admin_ban: true,
            ..Default::default()
        };
        assert_eq!(keys(&effective(&[], flags)), (vec![], vec!["players.ban"]));
    }

    #[test]
    fn explicit_and_implicit_are_unioned_and_deduplicated() {
        let flags = LegacyFlags {
            admin_full: true,
            admin_ban: true,
            mod_full: true,
        };
        let e = effective(&[Role::Admin, Role::Organizer, Role::Admin], flags);
        assert_eq!(e.roles, vec![Role::Admin, Role::Moderator, Role::Organizer]);
        assert_eq!(e.permissions.len(), Permission::ALL.len());
        let mut sorted = e.permissions.clone();
        sorted.sort_by_key(|p| p.as_str());
        assert_eq!(e.permissions, sorted);
    }

    #[test]
    fn moderator_with_ban_flag_has_no_duplicate_permission() {
        let flags = LegacyFlags {
            admin_ban: true,
            ..Default::default()
        };
        let e = effective(&[Role::Moderator], flags);
        assert_eq!(
            e.permissions,
            vec![Permission::PlayersApprove, Permission::PlayersBan]
        );
    }
}
