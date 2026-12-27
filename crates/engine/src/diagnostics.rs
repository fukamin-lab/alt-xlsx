//! The host supplies the process log language. Headless clients default to English.
use std::fmt::Display;
use std::sync::{
    OnceLock,
    atomic::{AtomicBool, Ordering},
};
type Translate = fn(&'static str) -> &'static str;
static JAPANESE: OnceLock<Translate> = OnceLock::new();
static ENABLED: AtomicBool = AtomicBool::new(false);
pub fn configure(japanese: bool, translate: Translate) {
    JAPANESE.get_or_init(|| translate);
    ENABLED.store(japanese, Ordering::Relaxed);
}
/// Callers retain Rust formatting. Substitute in order without interpreting inserted values.
pub fn render(key: &'static str, args: &[&dyn Display]) -> String {
    use std::fmt::Write as _;
    let mut rest = if ENABLED.load(Ordering::Relaxed) { JAPANESE.get().map_or(key, |tr| tr(key)) } else { key };
    let mut result = String::new();
    for arg in args {
        let Some((head, field)) = rest.split_once('{') else { break };
        let Some((_, tail)) = field.split_once('}') else { break };
        result.push_str(head);
        let _ = write!(result, "{arg}");
        rest = tail;
    }
    result.push_str(rest);
    result
}
