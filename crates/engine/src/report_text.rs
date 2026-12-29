//! Translation supplied by the interactive host only while generating report cells.
//! Headless callers and other threads keep the original English defaults.
use std::cell::Cell;

type Translator = fn(&'static str) -> &'static str;
thread_local! {
    static TRANSLATOR: Cell<Translator> = const { Cell::new(std::convert::identity) };
}

pub fn with_translator<T>(translate: Translator, generate: impl FnOnce() -> T) -> T {
    struct Restore(Translator);
    impl Drop for Restore {
        fn drop(&mut self) {
            TRANSLATOR.set(self.0);
        }
    }
    let _restore = Restore(TRANSLATOR.replace(translate));
    generate()
}

pub(crate) fn tr(key: &'static str) -> &'static str {
    TRANSLATOR.get()(key)
}

pub(crate) fn filled(key: &'static str, field: &str, value: &str) -> String {
    tr(key).replacen(field, value, 1)
}
