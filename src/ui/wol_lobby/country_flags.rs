//! Country images for WOL:Locale02 through WOL:Locale37, in protocol order.

pub(crate) const WIDTH: i32 = 16;
pub(crate) const HEIGHT: u32 = 16;

pub(crate) const IMAGES: [&str; 36] = [
    "flag/us", "flag/ca", "flag/gb", "flag/de", "flag/fr", "flag/es", "flag/nl", "flag/be",
    "flag/at", "flag/ch", "flag/it", "flag/dk", "flag/se", "flag/no", "flag/fi", "flag/il",
    "flag/za", "flag/jp", "flag/kr", "flag/cn", "flag/sg", "flag/tw", "flag/my", "flag/au",
    "flag/nz", "flag/br", "flag/th", "flag/ar", "flag/ph", "flag/gr", "flag/ie", "flag/pl",
    "flag/pt", "flag/mx", "flag/ru", "flag/tr",
];

pub(crate) fn for_locale(locale: i32) -> Option<&'static str> {
    let index = usize::try_from(locale.checked_sub(2)?).ok()?;
    IMAGES.get(index).copied()
}

#[cfg(all(test, tests_ui))]
mod tests {
    use super::*;

    #[test]
    fn wol_countries_have_flags_and_other_locales_do_not() {
        assert_eq!(for_locale(2), Some("flag/us"));
        assert_eq!(for_locale(28), Some("flag/th"));
        assert_eq!(for_locale(37), Some("flag/tr"));
        for locale in [i32::MIN, -1, 0, 1, 38, i32::MAX] {
            assert_eq!(for_locale(locale), None);
        }
    }
}
