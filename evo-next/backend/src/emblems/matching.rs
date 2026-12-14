//! Fuzzy team-name matching against the football-logos.cc index. Pure functions.

/// Words that distinguish nothing between "Real Madrid CF" and "Real Madrid".
const STOPWORDS: &[&str] = &[
    "fc",
    "cf",
    "ac",
    "afc",
    "sc",
    "cd",
    "ud",
    "sd",
    "ca",
    "ssc",
    "as",
    "fk",
    "sk",
    "club",
    "de",
    "del",
    "da",
    "do",
    "di",
    "la",
    "el",
    "the",
    "deportivo",
    "football",
    "futbol",
    "calcio",
];

/// Words that mark a football-logos.cc entry as a national team page, not part of the name.
const NATIONAL_NOISE: &[&str] = &["national", "team"];

/// PES6 names that differ from the site's titles; applied to the normalised string.
const NATIONAL_ALIASES: &[(&str, &str)] = &[
    ("korea republic", "south korea"),
    ("republic of ireland", "ireland"),
    ("ireland republic", "ireland"),
    ("usa", "united states"),
    ("holland", "netherlands"),
];

/// One shared generic word ("Real", "Manchester") scores 0.5 and must not count as a match.
pub const MIN_SCORE: f32 = 0.6;

fn fold_char(c: char) -> Option<char> {
    let folded = match c {
        'á' | 'à' | 'â' | 'ä' | 'ã' | 'å' | 'ā' | 'ă' | 'ą' => 'a',
        'ç' | 'ć' | 'č' => 'c',
        'ď' | 'đ' => 'd',
        'é' | 'è' | 'ê' | 'ë' | 'ē' | 'ę' | 'ě' => 'e',
        'í' | 'ì' | 'î' | 'ï' | 'ī' | 'ı' => 'i',
        'ł' => 'l',
        'ñ' | 'ń' | 'ň' => 'n',
        'ó' | 'ò' | 'ô' | 'ö' | 'õ' | 'ø' | 'ō' | 'ő' => 'o',
        'ś' | 'š' | 'ş' | 'ș' => 's',
        'ť' | 'ț' | 'ţ' => 't',
        'ú' | 'ù' | 'û' | 'ü' | 'ū' | 'ů' | 'ű' => 'u',
        'ý' | 'ÿ' => 'y',
        'ź' | 'ż' | 'ž' => 'z',
        'ß' => 's',
        c if c.is_alphanumeric() => c,
        _ => return None,
    };
    Some(folded)
}

/// Lowercase, accents folded, punctuation turned into spaces.
fn fold(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for c in raw.chars().flat_map(char::to_lowercase) {
        out.push(fold_char(c).unwrap_or(' '));
    }
    out
}

fn tokens_of(folded: &str, drop_national_noise: bool) -> Vec<String> {
    let mut seen = Vec::new();
    for w in folded.split_whitespace() {
        let skip = STOPWORDS.contains(&w) || (drop_national_noise && NATIONAL_NOISE.contains(&w));
        if !skip && !seen.iter().any(|s| s == w) {
            seen.push(w.to_string());
        }
    }
    seen
}

/// Tokens of a PES6 team name. `national` also applies the country aliases.
pub fn normalize(raw: &str, national: bool) -> Vec<String> {
    let mut folded = format!(
        " {} ",
        fold(raw).split_whitespace().collect::<Vec<_>>().join(" ")
    );
    if national {
        for (from, to) in NATIONAL_ALIASES {
            folded = folded.replace(&format!(" {from} "), &format!(" {to} "));
        }
    }
    tokens_of(&folded, national)
}

/// 1.0 for identical token sets, otherwise Dice overlap, lifted to 0.85+ when one side is fully
/// contained in the other ("Inter" in "Inter Milan") so short names still surface.
pub fn score_tokens(a: &[String], b: &[String]) -> f32 {
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    let common = a.iter().filter(|t| b.contains(t)).count();
    if common == 0 {
        return 0.0;
    }
    if common == a.len() && common == b.len() {
        return 1.0;
    }
    let dice = 2.0 * common as f32 / (a.len() + b.len()) as f32;
    let contained = common == a.len() || common == b.len();
    if contained {
        dice.max(0.85 - 0.05 * (a.len().max(b.len()) - common) as f32)
    } else {
        dice
    }
}

/// Initials of a multi-word candidate equal to the game abbreviation ("RM" for Real Madrid)
/// is weak evidence on its own, so it only breaks ties.
pub fn abbr_bonus(abbr: &str, candidate_tokens: &[String]) -> f32 {
    let abbr = fold(abbr).replace(' ', "");
    if abbr.len() < 2 || candidate_tokens.len() < 2 {
        return 0.0;
    }
    let initials: String = candidate_tokens
        .iter()
        .filter_map(|t| t.chars().next())
        .collect();
    if initials == abbr {
        0.05
    } else {
        0.0
    }
}

/// Final score in [0, 1] of one team against one candidate.
pub fn score_team(name_tokens: &[String], abbr: &str, candidate_tokens: &[String]) -> f32 {
    let base = score_tokens(name_tokens, candidate_tokens);
    if base == 0.0 {
        return 0.0;
    }
    (base + abbr_bonus(abbr, candidate_tokens)).min(1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn n(s: &str) -> Vec<String> {
        normalize(s, false)
    }

    #[test]
    fn folds_accents_case_and_punctuation() {
        assert_eq!(n("Atlético Madrid"), ["atletico", "madrid"]);
        assert_eq!(n("PEÑAROL"), ["penarol"]);
        assert_eq!(n("Saint-Étienne"), ["saint", "etienne"]);
        assert_eq!(n("Bayern  München"), ["bayern", "munchen"]);
    }

    #[test]
    fn drops_common_club_words() {
        assert_eq!(n("FC Barcelona"), ["barcelona"]);
        assert_eq!(n("Real Madrid CF"), ["real", "madrid"]);
        assert_eq!(n("Club Deportivo Leganés"), ["leganes"]);
        assert_eq!(n("Racing Club de Avellaneda"), ["racing", "avellaneda"]);
    }

    #[test]
    fn fc_and_accents_do_not_change_the_score() {
        let a = n("FC Barcelona");
        let b = n("Barcelona");
        assert_eq!(score_tokens(&a, &b), 1.0);
        assert_eq!(
            score_tokens(&n("Atlético Madrid"), &n("Atletico Madrid")),
            1.0
        );
    }

    #[test]
    fn partial_overlap_scores_below_exact_and_unrelated_is_zero() {
        let exact = score_tokens(&n("Real Madrid"), &n("Real Madrid"));
        let near = score_tokens(&n("Real Madrid"), &n("Real Sociedad"));
        assert!(exact > near && near > 0.0 && near < MIN_SCORE);
        assert_eq!(score_tokens(&n("Boca Juniors"), &n("Chelsea")), 0.0);
    }

    #[test]
    fn contained_names_clear_the_threshold() {
        let s = score_tokens(&n("Inter"), &n("Inter Milan"));
        assert!((MIN_SCORE..1.0).contains(&s), "{s}");
    }

    #[test]
    fn national_teams_ignore_national_team_suffix_and_use_aliases() {
        let site = normalize("Argentina National Team", true);
        assert_eq!(score_tokens(&normalize("Argentina", true), &site), 1.0);
        let kr = normalize("Korea Republic", true);
        let site_kr = normalize("South Korea National Team", true);
        assert_eq!(score_tokens(&kr, &site_kr), 1.0);
        assert_eq!(normalize("USA", true), normalize("United States", true));
    }

    #[test]
    fn abbr_only_breaks_ties() {
        let cand = n("Real Madrid");
        assert!(score_team(&n("Real Madrid"), "RM", &cand) <= 1.0);
        assert!(abbr_bonus("RM", &cand) > 0.0);
        assert_eq!(abbr_bonus("XYZ", &cand), 0.0);
        let cand2 = n("Real Sociedad");
        assert!(score_team(&n("Real Madrid"), "RMA", &cand2) < MIN_SCORE);
    }

    #[test]
    fn empty_inputs_score_zero() {
        assert_eq!(score_tokens(&[], &n("Chelsea")), 0.0);
        assert_eq!(score_team(&n("FC"), "", &n("Chelsea")), 0.0);
    }
}
