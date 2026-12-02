//! Allowed values for nationality and country. Same list as the legacy `weblm_countries` table
//! (setup/dbinit.sql) so values written here stay valid for the legacy site; kept sorted so
//! `GET /api/countries` needs no extra work.
pub const COUNTRIES: &[&str] = &[
    "Albania",
    "Algeria",
    "Argentina",
    "Australia",
    "Austria",
    "Bahrain",
    "Belgium",
    "Bosnia",
    "Brazil",
    "Bulgaria",
    "Canada",
    "Chile",
    "China",
    "Colombia",
    "Croatia",
    "Cyprus",
    "Czech Republic",
    "Denmark",
    "Dominican Republic",
    "Egypt",
    "England",
    "Estonia",
    "FYR Macedonia",
    "Finland",
    "France",
    "Georgia",
    "Germany",
    "Greece",
    "Hong Kong",
    "Hungary",
    "Iceland",
    "India",
    "Indonesia",
    "Iran",
    "Iraq",
    "Ireland",
    "Israel",
    "Italy",
    "Japan",
    "Jordan",
    "Kuwait",
    "Latvia",
    "Lebanon",
    "Liechtenstein",
    "Lithuania",
    "Luxembourg",
    "Malaysia",
    "Malta",
    "Mexico",
    "Moldova",
    "Montenegro",
    "Morocco",
    "Netherlands",
    "New Zealand",
    "North Vietnam",
    "Norway",
    "Palestine",
    "Panama",
    "Peru",
    "Poland",
    "Portugal",
    "Puerto Rico",
    "Qatar",
    "Romania",
    "Russia",
    "Scotland",
    "Serbia",
    "Singapore",
    "Slovakia",
    "Slovenia",
    "South Africa",
    "Spain",
    "Suriname",
    "Sweden",
    "Switzerland",
    "Syria",
    "Thailand",
    "Tunisia",
    "Turkey",
    "UAE",
    "Ukraine",
    "United Kingdom",
    "United States",
    "Uruguay",
    "Venezuela",
    "Vietnam",
    "Wales",
];

pub fn is_known(name: &str) -> bool {
    COUNTRIES.contains(&name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_is_sorted_unique_and_fits_the_legacy_columns() {
        assert!(COUNTRIES.windows(2).all(|w| w[0] < w[1]));
        assert!(COUNTRIES.iter().all(|c| c.chars().count() <= 40));
    }

    #[test]
    fn membership_is_exact() {
        assert!(is_known("Spain"));
        assert!(!is_known("spain"));
        assert!(!is_known(""));
    }
}
