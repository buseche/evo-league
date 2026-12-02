//! Tournament format: phase 1 (a league when one group, groups otherwise) plus an optional
//! final phase. Pure validation shared by the request layer and the services.

use std::fmt;

/// Rejection reason; the message never echoes raw input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormatError(pub &'static str);

impl fmt::Display for FormatError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

impl std::error::Error for FormatError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Phase1 {
    pub num_groups: u8,
    pub qualifiers_per_group: u8,
    pub legs: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FinalPhase {
    /// The phase 1 leader is the champion (needs a single group).
    None,
    /// `knockout_legs` applies to every round except the final.
    Knockout {
        knockout_legs: u8,
        final_legs: u8,
        third_place: bool,
    },
    League {
        legs: u8,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TournamentFormat {
    pub phase1: Phase1,
    pub final_phase: FinalPhase,
    /// False for a pure knockout: no phase 1, entries go straight into the bracket and
    /// `phase1` only holds neutral placeholder values.
    pub group_stage: bool,
}

/// Column values `(final_format, knockout_legs, final_legs, final_league_legs, third_place)`.
pub type FinalColumns = (&'static str, u8, u8, u8, bool);

impl FinalPhase {
    pub fn columns(self) -> FinalColumns {
        match self {
            Self::None => ("none", 1, 1, 1, false),
            Self::Knockout {
                knockout_legs,
                final_legs,
                third_place,
            } => ("knockout", knockout_legs, final_legs, 1, third_place),
            Self::League { legs } => ("league", 1, 1, legs, false),
        }
    }

    pub fn from_columns(
        kind: &str,
        knockout_legs: u8,
        final_legs: u8,
        league_legs: u8,
        third_place: bool,
    ) -> Option<Self> {
        match kind {
            "none" => Some(Self::None),
            "knockout" => Some(Self::Knockout {
                knockout_legs,
                final_legs,
                third_place,
            }),
            "league" => Some(Self::League { legs: league_legs }),
            _ => None,
        }
    }
}

fn check_legs(legs: u8, msg: &'static str) -> Result<(), FormatError> {
    (1..=2)
        .contains(&legs)
        .then_some(())
        .ok_or(FormatError(msg))
}

impl TournamentFormat {
    /// Pure knockout; `phase1` keeps the neutral values stored in the NOT NULL columns.
    pub fn knockout_only(knockout_legs: u8, final_legs: u8, third_place: bool) -> Self {
        Self {
            phase1: Phase1 {
                num_groups: 1,
                qualifiers_per_group: 1,
                legs: 1,
            },
            final_phase: FinalPhase::Knockout {
                knockout_legs,
                final_legs,
                third_place,
            },
            group_stage: false,
        }
    }

    pub fn qualifiers(&self) -> u32 {
        u32::from(self.phase1.num_groups) * u32::from(self.phase1.qualifiers_per_group)
    }

    pub fn validate(&self) -> Result<(), FormatError> {
        if !self.group_stage {
            return self.validate_knockout_only();
        }
        let p = &self.phase1;
        if !(1..=8).contains(&p.num_groups) {
            return Err(FormatError("numGroups must be between 1 and 8"));
        }
        if !(1..=4).contains(&p.qualifiers_per_group) {
            return Err(FormatError("qualifiersPerGroup must be between 1 and 4"));
        }
        check_legs(p.legs, "groupLegs must be 1 or 2")?;
        match self.final_phase {
            FinalPhase::None => {
                if p.num_groups != 1 {
                    return Err(FormatError(
                        "a tournament without a final phase needs one group",
                    ));
                }
                Ok(())
            }
            FinalPhase::Knockout {
                knockout_legs,
                final_legs,
                third_place,
            } => {
                check_legs(knockout_legs, "knockoutLegs must be 1 or 2")?;
                check_legs(final_legs, "finalLegs must be 1 or 2")?;
                self.check_qualifiers()?;
                if third_place && self.qualifiers() < 4 {
                    return Err(FormatError(
                        "a third-place match needs at least 4 qualifiers",
                    ));
                }
                Ok(())
            }
            FinalPhase::League { legs } => {
                check_legs(legs, "finalLeagueLegs must be 1 or 2")?;
                self.check_qualifiers()
            }
        }
    }

    /// Entry-count limits (2 to 64, 4 for third place) are checked at draw time.
    fn validate_knockout_only(&self) -> Result<(), FormatError> {
        let FinalPhase::Knockout {
            knockout_legs,
            final_legs,
            ..
        } = self.final_phase
        else {
            return Err(FormatError(
                "a tournament without a group stage must be a knockout",
            ));
        };
        check_legs(knockout_legs, "knockoutLegs must be 1 or 2")?;
        check_legs(final_legs, "finalLegs must be 1 or 2")
    }

    fn check_qualifiers(&self) -> Result<(), FormatError> {
        if self.qualifiers() < 2 {
            return Err(FormatError(
                "at least 2 players must qualify for the final phase",
            ));
        }
        Ok(())
    }
}
