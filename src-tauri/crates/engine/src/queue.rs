use std::collections::BTreeSet;

use model::{QueueMove, TorrentId};

pub fn reorder(queue: &[TorrentId], selected: &BTreeSet<TorrentId>, movement: QueueMove) -> Vec<TorrentId> {
    let mut result = queue.to_vec();
    match movement {
        QueueMove::Top => result.sort_by_key(|id| !selected.contains(id)),
        QueueMove::Bottom => result.sort_by_key(|id| selected.contains(id)),
        QueueMove::Up => {
            for index in 1..result.len() {
                if selected.contains(&result[index]) && !selected.contains(&result[index - 1]) {
                    result.swap(index, index - 1);
                }
            }
        }
        QueueMove::Down => {
            for index in (1..result.len()).rev() {
                if selected.contains(&result[index - 1]) && !selected.contains(&result[index]) {
                    result.swap(index, index - 1);
                }
            }
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn moved(selected: &str, movement: QueueMove) -> String {
        let queue: Vec<_> = "abcde".chars().map(String::from).collect();
        reorder(&queue, &selected.chars().map(String::from).collect(), movement).concat()
    }

    #[test]
    fn selected_torrents_keep_their_relative_order() {
        assert_eq!(moved("bd", QueueMove::Top), "bdace");
        assert_eq!(moved("bd", QueueMove::Bottom), "acebd");
        assert_eq!(moved("bd", QueueMove::Up), "badce");
        assert_eq!(moved("bd", QueueMove::Down), "acbed");
    }

    #[test]
    fn block_at_the_edge_stays_in_place() {
        assert_eq!(moved("ab", QueueMove::Up), "abcde");
        assert_eq!(moved("de", QueueMove::Down), "abcde");
        assert_eq!(moved("cd", QueueMove::Up), "acdbe");
    }
}
