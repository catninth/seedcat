use model::TorrentSource;

#[derive(Default)]
pub struct OpenRequests {
    waiting: Vec<TorrentSource>,
    listening: bool,
}

impl OpenRequests {
    pub fn add(&mut self, sources: Vec<TorrentSource>) -> Vec<TorrentSource> {
        let deliverable = if self.listening { sources.clone() } else { Vec::new() };
        self.waiting.extend(sources);
        deliverable
    }

    pub fn page_loading(&mut self) {
        self.listening = false;
    }

    pub fn screen_opened(&mut self) -> Vec<TorrentSource> {
        if std::mem::replace(&mut self.listening, true) { Vec::new() } else { self.waiting.clone() }
    }

    pub fn shown(&mut self, source: &TorrentSource) {
        if let Some(position) = self.waiting.iter().position(|waiting| waiting == source) {
            self.waiting.remove(position);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn magnet(name: &str) -> TorrentSource {
        TorrentSource::Magnet { uri: format!("magnet:?dn={name}") }
    }

    #[test]
    fn requests_wait_for_the_screen() {
        let mut requests = OpenRequests::default();
        assert_eq!(requests.add(vec![magnet("a")]), []);
        assert_eq!(requests.screen_opened(), [magnet("a")]);
        assert_eq!(requests.add(vec![magnet("b")]), [magnet("b")]);
    }

    #[test]
    fn a_reopened_screen_does_not_repeat_delivered_requests() {
        let mut requests = OpenRequests::default();
        requests.screen_opened();
        assert_eq!(requests.add(vec![magnet("a")]), [magnet("a")]);
        assert_eq!(requests.screen_opened(), []);
    }

    #[test]
    fn only_requests_never_shown_return_after_a_reload() {
        let mut requests = OpenRequests::default();
        requests.screen_opened();
        requests.add(vec![magnet("a"), magnet("b")]);
        requests.shown(&magnet("a"));
        requests.page_loading();
        assert_eq!(requests.screen_opened(), [magnet("b")]);
        requests.shown(&magnet("b"));
        requests.page_loading();
        assert_eq!(requests.screen_opened(), []);
    }
}
