use evo_next::patches::option_file::{parse_option_file, TeamKind};
use std::path::PathBuf;

const REAL_FILE: &str = "../../op_files/Pro Evolution CONMEBOL/save/folder1/KONAMI-WIN32PES6OPT";

fn real_file() -> Option<Vec<u8>> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(REAL_FILE);
    match std::fs::read(&path) {
        Ok(bytes) => Some(bytes),
        Err(_) => {
            println!(
                "skipping: real option file not present at {}",
                path.display()
            );
            None
        }
    }
}

#[test]
fn real_option_file_parses() {
    let Some(bytes) = real_file() else { return };
    let data = parse_option_file(&bytes).expect("checksums must validate");
    let clubs = data
        .teams
        .iter()
        .filter(|t| t.kind == TeamKind::Club)
        .count();
    assert!(clubs >= 1);
    assert!(data.teams.iter().all(|t| !t.name.is_empty()));
    assert!(data.players.iter().all(|p| !p.name.is_empty()));
    assert!(data
        .players
        .iter()
        .all(|p| p.index < 5000 || (32768..32952).contains(&p.index)));
    if std::env::var_os("OF_DUMP").is_some() {
        dump(&data);
    }
}

fn dump(data: &evo_next::patches::option_file::OptionFileData) {
    let clubs: Vec<_> = data
        .teams
        .iter()
        .filter(|t| t.kind == TeamKind::Club)
        .collect();
    println!(
        "clubs={} players={} warnings={:?}",
        clubs.len(),
        data.players.len(),
        data.warnings
    );
    for c in clubs.iter().take(20) {
        println!("club {} {} [{}]", c.index, c.name, c.abbr);
    }
    for c in clubs.iter().take(3) {
        let squad: Vec<_> = data
            .players
            .iter()
            .filter(|p| p.team_index == Some(c.index))
            .collect();
        println!(
            "squad of {} ({}): {:?}",
            c.name,
            squad.len(),
            squad.iter().take(8).map(|p| &p.name).collect::<Vec<_>>()
        );
    }
    let assigned = data
        .players
        .iter()
        .filter(|p| p.team_index.is_some())
        .count();
    println!("players with team={assigned}");
    for t in data.teams.iter().filter(|t| {
        t.kind == TeamKind::National && (38..56).collect::<Vec<u32>>().contains(&t.index)
    }) {
        let squad: Vec<_> = data
            .players
            .iter()
            .filter(|p| p.team_index == Some(t.index))
            .collect();
        println!(
            "nation {} {} ({}): {:?}",
            t.index,
            t.name,
            squad.len(),
            squad.iter().take(6).map(|p| &p.name).collect::<Vec<_>>()
        );
    }
    let bad: Vec<_> = data
        .players
        .iter()
        .filter(|p| p.name.contains('\u{FFFD}'))
        .map(|p| &p.name)
        .collect();
    println!("players with replacement chars: {:?}", bad);
    let badt: Vec<_> = data
        .teams
        .iter()
        .filter(|t| t.name.contains('\u{FFFD}') || t.abbr.contains('\u{FFFD}'))
        .map(|t| (&t.name, &t.abbr))
        .collect();
    println!("teams with replacement chars: {:?}", badt);
    println!(
        "edited players: {}",
        data.players.iter().filter(|p| p.index >= 32768).count()
    );
}
