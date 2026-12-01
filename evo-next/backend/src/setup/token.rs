//! In-memory setup token: random, never persisted, compared in constant time.
use std::sync::Mutex;

// Unambiguous alphabet (no 0/O, 1/I): 32 symbols so a masked byte is uniform.
const ALPHABET: &[u8; 32] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
const GROUPS: usize = 6;
const GROUP_LEN: usize = 5;

/// 30 symbols x 5 bits = 150 bits of entropy from the OS CSPRNG, as `XXXXX-XXXXX-...`.
pub fn generate() -> Result<String, getrandom::Error> {
    let mut buf = [0u8; GROUPS * GROUP_LEN];
    getrandom::fill(&mut buf)?;
    let symbols: Vec<char> = buf
        .iter()
        .map(|b| ALPHABET[usize::from(b & 31)] as char)
        .collect();
    Ok(symbols
        .chunks(GROUP_LEN)
        .map(|g| g.iter().collect::<String>())
        .collect::<Vec<_>>()
        .join("-"))
}

/// Length-independent in the number of compared bytes: no early exit on the first mismatch.
pub fn ct_eq(a: &[u8], b: &[u8]) -> bool {
    let mut diff = a.len() ^ b.len();
    for i in 0..a.len().max(b.len()) {
        let x = a.get(i).copied().unwrap_or(0);
        let y = b.get(i).copied().unwrap_or(0);
        diff |= usize::from(x ^ y);
    }
    diff == 0
}

/// Typing aids only: surrounding blanks and lower case are accepted, the alphabet is upper case.
fn normalize(candidate: &str) -> String {
    candidate.trim().to_ascii_uppercase()
}

#[derive(Default)]
pub struct SetupToken {
    value: Mutex<Option<String>>,
}

impl SetupToken {
    fn lock(&self) -> std::sync::MutexGuard<'_, Option<String>> {
        self.value.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn set(&self, token: String) {
        *self.lock() = Some(token);
    }

    pub fn clear(&self) {
        *self.lock() = None;
    }

    pub fn is_set(&self) -> bool {
        self.lock().is_some()
    }

    /// False when no token exists, so a stale request can never pass once setup is over.
    pub fn matches(&self, candidate: &str) -> bool {
        let guard = self.lock();
        let Some(token) = guard.as_deref() else {
            return false;
        };
        ct_eq(token.as_bytes(), normalize(candidate).as_bytes())
    }
}

impl std::fmt::Debug for SetupToken {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SetupToken(..)")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn format_is_six_groups_of_five_from_the_alphabet() {
        let t = generate().unwrap();
        let groups: Vec<&str> = t.split('-').collect();
        assert_eq!(groups.len(), 6);
        assert!(groups.iter().all(|g| g.len() == 5));
        assert!(t
            .bytes()
            .filter(|b| *b != b'-')
            .all(|b| ALPHABET.contains(&b)));
    }

    #[test]
    fn carries_at_least_128_bits() {
        let symbols = GROUPS * GROUP_LEN;
        let bits = symbols * ALPHABET.len().ilog2() as usize;
        assert!(bits >= 128, "{bits}");
    }

    #[test]
    fn tokens_are_unique() {
        let set: HashSet<String> = (0..500).map(|_| generate().unwrap()).collect();
        assert_eq!(set.len(), 500);
    }

    #[test]
    fn ct_eq_semantics() {
        assert!(ct_eq(b"abc", b"abc"));
        assert!(ct_eq(b"", b""));
        assert!(!ct_eq(b"abc", b"abd"));
        assert!(!ct_eq(b"abc", b"abcd"));
        assert!(!ct_eq(b"abcd", b"abc"));
        assert!(!ct_eq(b"", b"a"));
    }

    #[test]
    fn store_matches_only_while_set() {
        let s = SetupToken::default();
        assert!(!s.matches("anything"));
        s.set("ABCDE-23456".into());
        assert!(s.matches("ABCDE-23456"));
        assert!(s.matches("  abcde-23456 "));
        assert!(!s.matches("ABCDE-23457"));
        assert!(!s.matches(""));
        s.clear();
        assert!(!s.is_set());
        assert!(!s.matches("ABCDE-23456"));
    }

    #[test]
    fn debug_never_prints_the_value() {
        let s = SetupToken::default();
        s.set("SECRET".into());
        assert!(!format!("{s:?}").contains("SECRET"));
    }
}
