//! Permission keys are a stable API contract: the SPA and the audit trail refer to them by string.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Permission {
    TournamentsManage,
    PatchesManage,
    LobbiesManage,
    ServerRestart,
    BrandingManage,
    PlayersApprove,
    PlayersBan,
    RolesManage,
    GuideManage,
}

impl Permission {
    pub const ALL: [Permission; 9] = [
        Self::TournamentsManage,
        Self::PatchesManage,
        Self::LobbiesManage,
        Self::ServerRestart,
        Self::BrandingManage,
        Self::PlayersApprove,
        Self::PlayersBan,
        Self::RolesManage,
        Self::GuideManage,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::TournamentsManage => "tournaments.manage",
            Self::PatchesManage => "patches.manage",
            Self::LobbiesManage => "lobbies.manage",
            Self::ServerRestart => "server.restart",
            Self::BrandingManage => "branding.manage",
            Self::PlayersApprove => "players.approve",
            Self::PlayersBan => "players.ban",
            Self::RolesManage => "roles.manage",
            Self::GuideManage => "guide.manage",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.as_str() == raw)
    }

    /// Spanish label shown in the admin UI.
    pub fn label(self) -> &'static str {
        match self {
            Self::TournamentsManage => "Gestionar torneos",
            Self::PatchesManage => "Gestionar parches",
            Self::LobbiesManage => "Gestionar lobbies",
            Self::ServerRestart => "Reiniciar el servidor de juego",
            Self::BrandingManage => "Gestionar la marca del sitio",
            Self::PlayersApprove => "Aprobar jugadores",
            Self::PlayersBan => "Banear jugadores",
            Self::RolesManage => "Gestionar roles",
            Self::GuideManage => "Gestionar la guia Como jugar",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_round_trip_and_are_unique() {
        let mut seen = std::collections::HashSet::new();
        for p in Permission::ALL {
            assert_eq!(Permission::parse(p.as_str()), Some(p));
            assert!(seen.insert(p.as_str()));
        }
        assert_eq!(Permission::parse("nope"), None);
        assert_eq!(Permission::parse("Tournaments.manage"), None);
    }
}
