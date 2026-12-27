use model::Settings;
use windows_registry::{Key, Result, Type, Value};

use crate::launch::IN_TRAY;

const PROGRAM: &str = "SeedCat";
const TORRENT_CLASS: &str = "SeedCat.Torrent";
const MAGNET_CLASS: &str = "SeedCat.Magnet";
const REPLACED: &str = r"Software\SeedCat\Replaced";
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const PERMANENT_KEYS: [&str; 4] = ["Software", r"Software\Classes", r"Software\RegisteredApplications", RUN];

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Registration {
    pub start_with_windows: bool,
    pub torrent_files: bool,
    pub magnet_links: bool,
}

impl From<&Settings> for Registration {
    fn from(settings: &Settings) -> Self {
        Self { start_with_windows: settings.start_with_windows, torrent_files: settings.associate_torrent_files, magnet_links: settings.associate_magnet_links }
    }
}

struct Entry {
    path: String,
    name: &'static str,
    data: String,
    wanted: bool,
}

impl Entry {
    fn journal_name(&self) -> String {
        format!(r"{}\{}", self.path, self.name)
    }

    fn is_ours(&self, value: &Value) -> bool {
        String::try_from(value.clone()).is_ok_and(|text| text == self.data || text.to_lowercase().contains("seedcat"))
    }
}

pub fn register(root: &Key, wanted: Registration, program: &str) -> Result<()> {
    let entries = entries(wanted, program);
    for entry in entries.iter().filter(|entry| !entry.wanted) {
        restore(root, entry)?;
    }
    remove_if_empty(root, REPLACED)?;
    entries.iter().filter(|entry| entry.wanted).try_for_each(|entry| write(root, entry))
}

fn entries(wanted: Registration, program: &str) -> Vec<Entry> {
    let Registration { start_with_windows, torrent_files, magnet_links } = wanted;
    let any = torrent_files || magnet_links;
    let open = format!(r#""{program}" "%1""#);
    let class = |name: &str, rest: &str| format!(r"Software\Classes\{name}{rest}");
    let entry = |wanted: bool, path: String, name: &'static str, data: &str| Entry { path, name, data: data.to_owned(), wanted };
    let capabilities = |rest: &str| format!(r"Software\SeedCat\Capabilities{rest}");
    vec![
        entry(start_with_windows, RUN.to_owned(), PROGRAM, &format!(r#""{program}" {IN_TRAY}"#)),
        entry(torrent_files, class(TORRENT_CLASS, ""), "", "Torrentfájl"),
        entry(torrent_files, class(TORRENT_CLASS, r"\DefaultIcon"), "", &format!(r#""{program}",0"#)),
        entry(torrent_files, class(TORRENT_CLASS, r"\shell\open\command"), "", &open),
        entry(torrent_files, class(".torrent", r"\OpenWithProgids"), TORRENT_CLASS, ""),
        entry(torrent_files, class(".torrent", ""), "", TORRENT_CLASS),
        entry(torrent_files, capabilities(r"\FileAssociations"), ".torrent", TORRENT_CLASS),
        entry(magnet_links, class(MAGNET_CLASS, ""), "", "Magnet-hivatkozás"),
        entry(magnet_links, class(MAGNET_CLASS, ""), "URL Protocol", ""),
        entry(magnet_links, class(MAGNET_CLASS, r"\shell\open\command"), "", &open),
        entry(magnet_links, class("magnet", ""), "URL Protocol", ""),
        entry(magnet_links, class("magnet", r"\shell\open\command"), "", &open),
        entry(magnet_links, capabilities(r"\URLAssociations"), "magnet", MAGNET_CLASS),
        entry(any, capabilities(""), "ApplicationName", PROGRAM),
        entry(any, capabilities(""), "ApplicationDescription", PROGRAM),
        entry(any, r"Software\RegisteredApplications".to_owned(), PROGRAM, &capabilities("")),
    ]
}

fn write(root: &Key, entry: &Entry) -> Result<()> {
    let current = value(root, &entry.path, entry.name);
    let journal = root.create(REPLACED)?;
    if journal.get_value(entry.journal_name()).is_err() {
        if current.as_ref().is_some_and(|current| String::try_from(current.clone()).is_ok_and(|text| text == entry.data)) {
            return Ok(());
        }
        match current.as_ref().filter(|current| !entry.is_ours(current)) {
            Some(previous) => journal.set_value(entry.journal_name(), previous)?,
            None => journal.set_bytes(entry.journal_name(), Type::Bytes, &[])?,
        }
    } else if current.is_some_and(|current| !entry.is_ours(&current)) {
        return Ok(());
    }
    root.create(&entry.path)?.set_string(entry.name, &entry.data)
}

fn restore(root: &Key, entry: &Entry) -> Result<()> {
    let Some(previous) = value(root, REPLACED, &entry.journal_name()) else { return Ok(()) };
    if value(root, &entry.path, entry.name).is_some_and(|current| entry.is_ours(&current)) {
        let key = root.create(&entry.path)?;
        if previous.ty() == Type::Bytes {
            key.remove_value(entry.name)?;
        } else {
            key.set_value(entry.name, &previous)?;
        }
    }
    remove_if_empty(root, &entry.path)?;
    root.create(REPLACED)?.remove_value(entry.journal_name())
}

fn value(root: &Key, path: &str, name: &str) -> Option<Value> {
    root.open(path).ok()?.get_value(name).ok()
}

fn remove_if_empty(root: &Key, path: &str) -> Result<()> {
    let mut path = path;
    while !PERMANENT_KEYS.contains(&path) {
        if let Ok(key) = root.open(path) {
            if key.keys()?.next().is_some() || key.values()?.next().is_some() {
                return Ok(());
            }
            drop(key);
            root.remove_tree(path)?;
        }
        let Some((parent, _)) = path.rsplit_once('\\') else { return Ok(()) };
        path = parent;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::process;

    use windows_registry::CURRENT_USER;

    use super::*;

    const EVERYTHING: Registration = Registration { start_with_windows: true, torrent_files: true, magnet_links: true };
    const PROGRAM_PATH: &str = r"C:\Mappa\seedcat.exe";
    const OTHER: &str = r#""C:\mas.exe" "%1""#;

    struct Sandbox {
        path: String,
        root: Key,
    }

    impl Sandbox {
        fn new(name: &str) -> Self {
            let path = format!(r"Software\SeedCat-teszt-{}-{name}", process::id());
            Self { root: CURRENT_USER.create(&path).unwrap(), path }
        }

        fn text(&self, path: &str, name: &str) -> Option<String> {
            self.root.open(path).ok()?.get_string(name).ok()
        }

        fn content(&self) -> Vec<String> {
            let mut found = Vec::new();
            collect(&self.root, "", &mut found);
            found
        }
    }

    impl Drop for Sandbox {
        fn drop(&mut self) {
            let _ = CURRENT_USER.remove_tree(&self.path);
        }
    }

    fn collect(key: &Key, path: &str, found: &mut Vec<String>) {
        found.extend(key.values().unwrap().map(|(name, value)| format!("{path}|{name}|{:?}|{:?}", value.ty(), value.as_wide())));
        for name in key.keys().unwrap() {
            let path = format!(r"{path}\{name}");
            found.push(path.clone());
            collect(&key.open(&name).unwrap(), &path, found);
        }
        found.sort();
    }

    #[test]
    fn withdrawal_restores_the_previous_program() {
        let sandbox = Sandbox::new("vissza");
        let root = &sandbox.root;
        root.create(r"Software\Classes\.torrent").unwrap().set_string("", "Mas.Program").unwrap();
        root.create(r"Software\Classes\magnet").unwrap().set_string("URL Protocol", "").unwrap();
        root.create(r"Software\Classes\magnet\shell\open\command").unwrap().set_expand_string("", OTHER).unwrap();
        root.create(RUN).unwrap().set_string("Mas", "mas.exe").unwrap();
        root.create(r"Software\RegisteredApplications").unwrap();
        let before = sandbox.content();

        register(root, EVERYTHING, PROGRAM_PATH).unwrap();
        register(root, EVERYTHING, PROGRAM_PATH).unwrap();
        assert_eq!(sandbox.text(r"Software\Classes\.torrent", "").as_deref(), Some(TORRENT_CLASS));
        assert_eq!(sandbox.text(r"Software\Classes\magnet\shell\open\command", "").as_deref(), Some(r#""C:\Mappa\seedcat.exe" "%1""#));
        assert_eq!(sandbox.text(RUN, PROGRAM).as_deref(), Some(r#""C:\Mappa\seedcat.exe" --tray"#));

        register(root, Registration::default(), PROGRAM_PATH).unwrap();
        assert_eq!(sandbox.content(), before);
    }

    #[test]
    fn a_program_that_took_over_later_is_left_alone() {
        let sandbox = Sandbox::new("masik");
        let root = &sandbox.root;
        register(root, EVERYTHING, PROGRAM_PATH).unwrap();
        root.create(r"Software\Classes\.torrent").unwrap().set_string("", "Mas.Program").unwrap();
        register(root, EVERYTHING, PROGRAM_PATH).unwrap();
        assert_eq!(sandbox.text(r"Software\Classes\.torrent", "").as_deref(), Some("Mas.Program"));
        register(root, Registration::default(), PROGRAM_PATH).unwrap();
        assert_eq!(sandbox.text(r"Software\Classes\.torrent", "").as_deref(), Some("Mas.Program"));
    }

    #[test]
    fn a_moved_program_updates_its_entries_and_shared_ones_stay() {
        let sandbox = Sandbox::new("mozgatas");
        let root = &sandbox.root;
        register(root, EVERYTHING, r"C:\Regi\seedcat.exe").unwrap();
        register(root, Registration { torrent_files: false, ..EVERYTHING }, PROGRAM_PATH).unwrap();
        assert_eq!(sandbox.text(r"Software\Classes\magnet\shell\open\command", "").as_deref(), Some(r#""C:\Mappa\seedcat.exe" "%1""#));
        assert_eq!(sandbox.text(r"Software\Classes\.torrent", ""), None);
        assert_eq!(sandbox.text(r"Software\RegisteredApplications", PROGRAM).as_deref(), Some(r"Software\SeedCat\Capabilities"));
    }

    #[test]
    fn nothing_requested_leaves_no_trace() {
        let sandbox = Sandbox::new("ures");
        register(&sandbox.root, Registration::default(), PROGRAM_PATH).unwrap();
        assert_eq!(sandbox.content(), Vec::<String>::new());
    }
}
