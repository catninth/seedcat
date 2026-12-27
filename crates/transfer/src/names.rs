use std::path::{Component, Path};

const FORBIDDEN: [char; 9] = ['<', '>', ':', '"', '/', '\\', '|', '?', '*'];

pub fn windows_file_name(name: &str) -> String {
    let replaced: String = name
        .chars()
        .map(|character| {
            if is_forbidden(character) {
                '_'
            } else {
                character
            }
        })
        .collect();
    let trimmed = replaced.trim_end_matches(['.', ' ']);
    if trimmed.is_empty() {
        return "_".into();
    }
    if is_device_name(trimmed) {
        format!("_{trimmed}")
    } else {
        trimmed.into()
    }
}

fn is_forbidden(character: char) -> bool {
    FORBIDDEN.contains(&character) || character.is_control()
}

fn is_device_name(name: &str) -> bool {
    let stem = name
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end()
        .to_uppercase();
    if ["CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$"].contains(&stem.as_str()) {
        return true;
    }
    ["COM", "LPT"].iter().any(|prefix| {
        stem.strip_prefix(prefix).is_some_and(|number| {
            let mut characters = number.chars();
            matches!(
                (characters.next(), characters.next()),
                (Some('0'..='9' | '¹' | '²' | '³'), None)
            )
        })
    })
}

pub fn is_safe_relative(path: &Path) -> bool {
    !path.as_os_str().is_empty()
        && path.components().all(|component| match component {
            Component::Normal(name) => name
                .to_str()
                .is_some_and(|name| !name.contains(is_forbidden)),
            _ => false,
        })
}

pub fn is_safe_absolute(path: &Path) -> bool {
    path.is_absolute()
        && path.components().all(|component| match component {
            Component::ParentDir => false,
            Component::Normal(name) => name
                .to_str()
                .is_some_and(|name| !name.contains(is_forbidden)),
            _ => true,
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn makes_names_valid_on_windows() {
        for (input, expected) in [
            ("a<b>c:d\"e/f\\g|h?i*j", "a_b_c_d_e_f_g_h_i_j"),
            ("pont. .", "pont"),
            ("...", "_"),
            ("", "_"),
            ("nul.txt", "_nul.txt"),
            ("Com1", "_Com1"),
            ("COM10", "COM10"),
            ("console", "console"),
            ("sor\ntörés", "sor_törés"),
            ("árvíztűrő", "árvíztűrő"),
        ] {
            assert_eq!(windows_file_name(input), expected);
        }
    }

    #[test]
    fn recognizes_escaping_paths() {
        for path in [
            "",
            "..",
            "a\\..\\b",
            "\\a",
            "C:a",
            "C:\\a",
            "a:b",
            "a\0b",
            "a/../../b",
        ] {
            assert!(!is_safe_relative(Path::new(path)), "{path}");
        }
        assert!(is_safe_relative(Path::new("a\\b.txt")));
        for path in ["a", "\\a", "C:a", "C:\\a\\..\\b", "C:\\a:b"] {
            assert!(!is_safe_absolute(Path::new(path)), "{path}");
        }
        assert!(is_safe_absolute(Path::new("C:\\a")));
        assert!(is_safe_absolute(Path::new("\\\\gep\\megosztas\\a")));
    }
}
