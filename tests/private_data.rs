use std::path::Path;
use std::process::Command;
use std::{env, fs};

const FORBIDDEN_FILES: [&str; 2] = ["resume.dat", "settings.dat"];
const FORBIDDEN_EXTENSIONS: [&str; 3] = ["torrent", "tkbackup", "resume"];
const PASSKEY_LENGTH: usize = 32;
const SHORTEST_NAME: usize = 12;

fn has_passkey(text: &str) -> bool {
    text.split(|character: char| character.is_whitespace() || "\"'".contains(character))
        .filter(|word| word.contains("announce"))
        .any(|word| word.split(|character: char| !character.is_ascii_hexdigit()).any(|part| part.len() >= PASSKEY_LENGTH))
}

fn has_user_folder(text: &str, user: &str) -> bool {
    let text = text.replace('\\', "/").replace("//", "/");
    let folder = format!("/users/{user}");
    text.match_indices(&folder).any(|(start, _)| !text[start + folder.len()..].starts_with(|next: char| next.is_alphanumeric() || next == '_'))
}

fn is_forbidden(path: &Path) -> bool {
    let name = path.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
    FORBIDDEN_FILES.contains(&name.as_str()) || FORBIDDEN_EXTENSIONS.iter().any(|extension| name.ends_with(&format!(".{extension}")))
}

fn own_torrents() -> Vec<String> {
    let folder = Path::new(&env::var_os("APPDATA").unwrap_or_default()).join("uTorrent");
    let names = fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.file_name().to_string_lossy().to_lowercase());
    names.filter_map(|name| name.strip_suffix(".torrent").map(str::to_owned)).filter(|name| name.len() >= SHORTEST_NAME).collect()
}

#[test]
fn the_repository_holds_no_private_data() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let listed = Command::new("git").args(["ls-files", "-co", "--exclude-standard", "-z"]).current_dir(root).output().expect("git should run");
    assert!(listed.status.success());
    let listed = String::from_utf8(listed.stdout).unwrap();
    let (user, torrents) = (env::var("USERNAME").unwrap_or_default().to_lowercase(), own_torrents());
    let mut problems = Vec::new();
    for file in listed.split('\0').filter(|file| !file.is_empty() && *file != "Cargo.lock") {
        let Ok(bytes) = fs::read(root.join(file)) else { continue };
        let text = String::from_utf8_lossy(&bytes).to_lowercase();
        let found = [
            ("tiltott fájltípus", is_forbidden(Path::new(file))),
            ("passkey a tracker címében", has_passkey(&text)),
            ("felhasználói mappa", !user.is_empty() && has_user_folder(&text, &user)),
            ("saját torrent neve", torrents.iter().any(|name| text.contains(name))),
        ];
        problems.extend(found.iter().filter(|(_, found)| *found).map(|(problem, _)| format!("{file}: {problem}")));
    }
    assert!(problems.is_empty(), "személyes adat a repóban: {problems:#?}");
}

#[test]
fn private_data_is_recognised() {
    let key = "0123456789abcdef".repeat(2);
    assert!(has_passkey(&format!("https://minta.example/{key}/announce")));
    assert!(has_passkey(&format!("\"https://minta.example/announce?passkey={key}\"")));
    assert!(!has_passkey("http://minta.example/announce?passkey=titkoskulcs"));
    assert!(has_user_folder(r"c:\\users\\minta\\letöltések", "minta") && has_user_folder(r"c:\users\minta", "minta"));
    assert!(!has_user_folder(r"c:\users\mintakata", "minta"));
    assert!(is_forbidden(Path::new("a/resume.dat")) && is_forbidden(Path::new("a/valami.torrent")) && !is_forbidden(Path::new("a/torrent.rs")));
}
