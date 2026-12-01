//! The program's name and everything spelled from it, in one place, so
//! renaming Veer means changing only this file.

/// The program's name, as people read it.
pub(crate) const NAME: &str = "Veer";

/// The name in lower case: the program's file, its settings folder and
/// the start of its installer's name.
pub(crate) const APP_ID: &str = "veer";

/// Where new builds are published.
pub(crate) const UPDATE_REPO: &str = "Rhyslos/Veer-Game-Engine";

/// The installer each release carries.
pub(crate) const INSTALLER_NAME: &str = "veer-setup.exe";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_names_agree() {
        assert_eq!(APP_ID, NAME.to_lowercase());
        assert_eq!(INSTALLER_NAME, format!("{APP_ID}-setup.exe"));
        assert_eq!(UPDATE_REPO.matches('/').count(), 1);
    }
}
