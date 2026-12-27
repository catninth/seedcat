const HIDDEN: &str = "••••";
const PUBLIC_SEGMENTS: [&str; 6] = ["announce", "announce.php", "announce.jsp", "ann", "scrape", "tracker"];
const LONGEST_PUBLIC_HOST_LABEL: usize = 19;
const SHORTEST_SECRET: usize = 6;

pub fn mask_url(url: &str) -> String {
    let Some((scheme, rest)) = url.split_once("://") else { return HIDDEN.to_owned() };
    let (location, query) = split_query(rest);
    let mut segments = location.split('/');
    let host = mask_host(segments.next().unwrap_or_default());
    let path: String = segments.map(|segment| format!("/{}", if is_public(segment) { segment } else { HIDDEN })).collect();
    let query = if query.is_empty() { String::new() } else { format!("?{HIDDEN}") };
    format!("{scheme}://{host}{path}{query}")
}

pub fn mask_message(message: &str, url: &str) -> String {
    let masked = message.replace(url, &mask_url(url));
    let Some((_, rest)) = url.split_once("://") else { return masked };
    let (location, query) = split_query(rest);
    let mut secrets: Vec<&str> = location.split('/').skip(1).chain(query.split(['&', '='])).filter(|part| part.len() >= SHORTEST_SECRET && !is_public(part)).collect();
    secrets.extend(location.split('/').next().and_then(|authority| authority.rsplit_once('@')).map(|(credentials, _)| credentials));
    secrets.sort_by_key(|secret| std::cmp::Reverse(secret.len()));
    secrets.into_iter().fold(masked, |text, secret| text.replace(secret, HIDDEN))
}

fn split_query(text: &str) -> (&str, &str) {
    text.split_once(['?', '#']).unwrap_or((text, ""))
}

fn mask_host(authority: &str) -> String {
    let host = authority.rsplit_once('@').map_or(authority, |(_, host)| host);
    host.split('.').map(|label| if label.len() > LONGEST_PUBLIC_HOST_LABEL { HIDDEN } else { label }).collect::<Vec<_>>().join(".")
}

fn is_public(segment: &str) -> bool {
    segment.is_empty() || PUBLIC_SEGMENTS.contains(&segment.to_ascii_lowercase().as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secrets_never_survive_masking() {
        assert_eq!(mask_url("https://tracker.example/titkoskulcs/announce"), "https://tracker.example/••••/announce");
        assert_eq!(mask_url("https://tracker.example:8080/announce.php?passkey=titkoskulcs"), "https://tracker.example:8080/announce.php?••••");
        assert_eq!(mask_url("https://nev:jelszo@tracker.example/announce"), "https://tracker.example/announce");
        assert_eq!(mask_url("https://abcdefghijklmnopqrstuvwxyz.tracker.example/announce"), "https://••••.tracker.example/announce");
        assert_eq!(mask_url("titkoskulcs"), "••••");
    }

    #[test]
    fn tracker_messages_lose_their_secrets() {
        let url = "https://tracker.example/titkoskulcs/announce?uid=masiktitok";
        assert_eq!(mask_message("titkoskulcs nem regisztrált (masiktitok)", url), "•••• nem regisztrált (••••)");
        assert_eq!(mask_message(&format!("hiba: {url}"), url), "hiba: https://tracker.example/••••/announce?••••");
        assert_eq!(mask_message("unregistered torrent", url), "unregistered torrent");
    }
}
