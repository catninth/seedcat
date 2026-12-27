use std::collections::HashMap;

use model::{ImportItem, ImportProblem, PathReplacement};

pub type Choices = HashMap<String, bool>;

pub fn problem_label(problem: ImportProblem) -> &'static str {
    match problem {
        ImportProblem::MissingTorrent => "Hiányzik a .torrent fájl",
        ImportProblem::MissingData => "Nem találhatók a letöltött fájlok",
        ImportProblem::SizeMismatch => "Eltér a fájlok mérete",
        ImportProblem::Unreadable => "Nem olvasható",
        ImportProblem::AlreadyAdded => "Már a listában van",
    }
}

pub fn is_importable(item: &ImportItem, overwrite_existing: bool) -> bool {
    item.problem.is_none() || item.problem == Some(ImportProblem::AlreadyAdded) && overwrite_existing
}

pub fn is_chosen(item: &ImportItem, choices: &Choices, overwrite_existing: bool) -> bool {
    let preselected = item.problem.is_none() && !item.writes_outside_save_path;
    is_importable(item, overwrite_existing) && choices.get(&item.key).copied().unwrap_or(preselected)
}

pub fn item_notice(item: &ImportItem) -> Option<String> {
    let notices: Vec<_> = [
        item.problem.map(problem_label),
        item.writes_outside_save_path.then_some("A mappáján kívül is ír"),
        (item.problem.is_none() && item.needs_full_check).then_some("Teljes ellenőrzés kell"),
    ]
    .into_iter()
    .flatten()
    .collect();
    (!notices.is_empty()).then(|| notices.join(", "))
}

pub fn filled_replacements(replacements: &[PathReplacement]) -> Vec<PathReplacement> {
    let trimmed = replacements.iter().map(|item| PathReplacement { from: item.from.trim().to_owned(), to: item.to.trim().to_owned() });
    trimmed.filter(|item| !item.from.is_empty() && !item.to.is_empty()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(problem: Option<ImportProblem>, outside: bool) -> ImportItem {
        ImportItem {
            key: "a".into(),
            name: "minta".into(),
            save_path: "D:\\Minta".into(),
            total_bytes: 1,
            uploaded_bytes: 0,
            seeding_seconds: 0,
            needs_full_check: false,
            writes_outside_save_path: outside,
            problem,
        }
    }

    fn choice(value: bool) -> Choices {
        HashMap::from([("a".to_owned(), value)])
    }

    #[test]
    fn a_torrent_writing_outside_its_folder_is_chosen_only_by_the_user() {
        let outside = item(None, true);
        assert!(!is_chosen(&outside, &Choices::new(), false));
        assert!(is_chosen(&outside, &choice(true), false));
        assert!(item_notice(&outside).unwrap().contains("mappáján kívül"));
    }

    #[test]
    fn the_choice_follows_the_found_files_until_the_user_decides() {
        assert!(!is_chosen(&item(Some(ImportProblem::MissingData), false), &Choices::new(), false));
        assert!(is_chosen(&item(None, false), &Choices::new(), false));
        assert!(!is_chosen(&item(None, false), &choice(false), false));
    }

    #[test]
    fn a_torrent_the_import_would_reject_cannot_be_chosen() {
        for problem in [ImportProblem::MissingData, ImportProblem::SizeMismatch, ImportProblem::MissingTorrent, ImportProblem::Unreadable] {
            assert!(!is_chosen(&item(Some(problem), false), &choice(true), true), "{problem:?}");
        }
    }

    #[test]
    fn a_listed_torrent_needs_both_overwriting_and_an_explicit_choice() {
        let listed = item(Some(ImportProblem::AlreadyAdded), false);
        assert!(!is_chosen(&listed, &choice(true), false));
        assert!(!is_chosen(&listed, &Choices::new(), true));
        assert!(is_chosen(&listed, &choice(true), true));
    }

    #[test]
    fn half_filled_replacements_are_ignored() {
        let replacement = |from: &str, to: &str| PathReplacement { from: from.into(), to: to.into() };
        assert_eq!(filled_replacements(&[replacement(" C:\\a ", "D:\\a"), replacement("C:\\b", " ")]), [replacement("C:\\a", "D:\\a")]);
    }
}
