use std::collections::{HashMap, HashSet};

use model::{FilePriority, TorrentFile};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Checked {
    No,
    Partly,
    Yes,
}

impl From<bool> for Checked {
    fn from(checked: bool) -> Self {
        if checked { Self::Yes } else { Self::No }
    }
}

impl Checked {
    pub fn of(count: usize, total: usize) -> Self {
        match count {
            0 => Self::No,
            count if count == total => Self::Yes,
            _ => Self::Partly,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Totals {
    pub size_bytes: u64,
    pub progress: f64,
    pub checked: Checked,
    pub priority: Option<FilePriority>,
}

#[derive(Clone, Debug)]
pub struct FileNode {
    pub path: String,
    pub name: String,
    pub depth: usize,
    pub folder: bool,
    pub files: Vec<usize>,
    pub totals: Totals,
}

pub fn wanted_bytes(files: &[TorrentFile]) -> u64 {
    files.iter().filter(|file| file.priority != FilePriority::Skip).map(|file| file.size_bytes).sum()
}

fn totals<'a>(files: impl Iterator<Item = &'a TorrentFile>) -> Totals {
    let (mut size_bytes, mut wanted, mut completed, mut count, mut kept) = (0, 0, 0, 0, 0);
    let mut priority = Some(FilePriority::Skip);
    for file in files {
        size_bytes += file.size_bytes;
        count += 1;
        if file.priority == FilePriority::Skip {
            continue;
        }
        priority = if kept == 0 || priority == Some(file.priority) { Some(file.priority) } else { None };
        kept += 1;
        wanted += file.size_bytes;
        completed += file.completed_bytes;
    }
    Totals { size_bytes, progress: if wanted > 0 { completed as f64 / wanted as f64 } else { 1.0 }, checked: Checked::of(kept, count), priority }
}

pub fn toggled_priority(files: &[TorrentFile], node: &FileNode) -> (Vec<u32>, FilePriority) {
    let inside = node.files.iter().map(|position| &files[*position]);
    if node.totals.checked == Checked::Yes {
        (inside.map(|file| file.index).collect(), FilePriority::Skip)
    } else {
        (inside.filter(|file| file.priority == FilePriority::Skip).map(|file| file.index).collect(), FilePriority::Normal)
    }
}

pub fn wanted_indexes(files: &[TorrentFile], node: &FileNode) -> Vec<u32> {
    node.files.iter().map(|position| &files[*position]).filter(|file| file.priority != FilePriority::Skip).map(|file| file.index).collect()
}

pub fn set_priority(files: &mut [TorrentFile], indexes: &[u32], priority: FilePriority) {
    let changed: HashSet<_> = indexes.iter().collect();
    files.iter_mut().filter(|file| changed.contains(&file.index)).for_each(|file| file.priority = priority);
}

#[derive(Default)]
struct Branch {
    children: Vec<Child>,
}

enum Child {
    Folder(usize),
    File(usize),
}

pub fn build(files: &[TorrentFile], collapsed: &HashSet<String>) -> Vec<FileNode> {
    let mut branches = vec![Branch::default()];
    let mut folders: Vec<(String, String, usize, Vec<usize>)> = vec![Default::default()];
    let mut known: HashMap<String, usize> = HashMap::new();
    for (position, file) in files.iter().enumerate() {
        let mut parts: Vec<_> = file.path.split(['\\', '/']).collect();
        parts.pop();
        let mut parent = 0;
        let mut path = String::new();
        for (depth, name) in parts.into_iter().enumerate() {
            path.push_str(name);
            path.push('/');
            parent = *known.entry(path.clone()).or_insert_with(|| {
                folders.push((path.clone(), name.to_owned(), depth, Vec::new()));
                branches.push(Branch::default());
                let folder = branches.len() - 1;
                branches[parent].children.push(Child::Folder(folder));
                folder
            });
            folders[parent].3.push(position);
        }
        branches[parent].children.push(Child::File(position));
    }
    let mut nodes = Vec::new();
    let mut waiting: Vec<(&Child, usize)> = branches[0].children.iter().rev().map(|child| (child, 0)).collect();
    while let Some((child, depth)) = waiting.pop() {
        match child {
            Child::File(position) => {
                let file = &files[*position];
                let name = file.path.rsplit(['\\', '/']).next().unwrap_or_default().to_owned();
                nodes.push(FileNode { path: format!("{}#{}", file.path, file.index), name, depth, folder: false, files: vec![*position], totals: totals([file].into_iter()) });
            }
            Child::Folder(folder) => {
                let (path, name, depth, inside) = &folders[*folder];
                if !collapsed.contains(path) {
                    waiting.extend(branches[*folder].children.iter().rev().map(|child| (child, depth + 1)));
                }
                let totals = totals(inside.iter().map(|position| &files[*position]));
                nodes.push(FileNode { path: path.clone(), name: name.clone(), depth: *depth, folder: true, files: inside.clone(), totals });
            }
        }
    }
    nodes
}

#[derive(Default)]
pub struct FileTree {
    files: Vec<TorrentFile>,
    nodes: Vec<FileNode>,
    collapsed: HashSet<String>,
    without_top: bool,
}

impl FileTree {
    pub fn new(files: Vec<TorrentFile>) -> Self {
        let nodes = build(&files, &HashSet::new());
        let without_top = nodes.first().is_some_and(|top| top.folder && top.files.len() == files.len());
        let collapsed = nodes.into_iter().skip(usize::from(without_top)).filter(|node| node.folder).map(|node| node.path).collect();
        let mut tree = Self { files, collapsed, without_top, ..Self::default() };
        tree.rebuild();
        tree
    }

    pub fn files(&self) -> &[TorrentFile] {
        &self.files
    }

    pub fn nodes(&self) -> &[FileNode] {
        &self.nodes
    }

    pub fn is_open(&self, node: &FileNode) -> bool {
        !self.collapsed.contains(&node.path)
    }

    pub fn replace(&mut self, files: Vec<TorrentFile>) {
        if self.files.is_empty() {
            *self = Self::new(files);
        } else if self.files != files {
            self.files = files;
            self.rebuild();
        }
    }

    pub fn fold(&mut self, path: &str) {
        if !self.collapsed.remove(path) {
            self.collapsed.insert(path.to_owned());
        }
        self.rebuild();
    }

    pub fn set_priority(&mut self, indexes: &[u32], priority: FilePriority) {
        set_priority(&mut self.files, indexes, priority);
        self.rebuild();
    }

    fn rebuild(&mut self) {
        self.nodes = build(&self.files, &self.collapsed);
        if self.without_top {
            self.nodes.remove(0);
            self.nodes.iter_mut().for_each(|node| node.depth -= 1);
        }
    }
}

#[cfg(test)]
mod tests {
    use FilePriority::{High, Low, Normal, Skip};

    use super::*;

    fn files(entries: &[(&str, FilePriority)]) -> Vec<TorrentFile> {
        let file = |(position, (path, priority)): (usize, &(&str, FilePriority))| TorrentFile {
            index: position as u32 * 10,
            path: (*path).to_owned(),
            size_bytes: 100,
            completed_bytes: if *priority == Skip { 0 } else { 25 },
            priority: *priority,
        };
        entries.iter().enumerate().map(file).collect()
    }

    fn mixed() -> Vec<TorrentFile> {
        files(&[("a/x/1", High), ("a/x/2", Skip), ("a/3", Low), ("b", Normal)])
    }

    fn open(files: &[TorrentFile]) -> Vec<FileNode> {
        build(files, &HashSet::new())
    }

    fn names(files: &[TorrentFile], collapsed: &str) -> Vec<String> {
        build(files, &HashSet::from([collapsed.to_owned()])).into_iter().map(|node| node.name).collect()
    }

    #[test]
    fn a_folder_shows_the_combined_state_of_everything_below_it() {
        assert_eq!(open(&mixed())[0].totals, Totals { size_bytes: 300, progress: 0.25, checked: Checked::Partly, priority: None });
        let skipped = files(&[("a/1", Skip), ("a/2", Skip)]);
        assert_eq!(open(&skipped)[0].totals, Totals { size_bytes: 200, progress: 1.0, checked: Checked::No, priority: Some(Skip) });
    }

    #[test]
    fn skipped_files_do_not_count_toward_their_folder() {
        let totals = open(&files(&[("a/1", High), ("a/2", Skip)]))[0].totals;
        assert_eq!(totals, Totals { size_bytes: 200, progress: 0.25, checked: Checked::Partly, priority: Some(High) });
    }

    #[test]
    fn ticking_a_partly_selected_folder_keeps_the_chosen_priorities() {
        let mut files = mixed();
        let (indexes, priority) = toggled_priority(&files, &open(&files)[0]);
        set_priority(&mut files, &indexes, priority);
        assert_eq!(files.iter().map(|file| file.priority).collect::<Vec<_>>(), [High, Normal, Low, Normal]);
    }

    #[test]
    fn unticking_a_full_folder_skips_only_its_own_files() {
        let mut files = files(&[("a/1", High), ("a/2", Low), ("ab/3", Normal)]);
        let (indexes, priority) = toggled_priority(&files, &open(&files)[0]);
        set_priority(&mut files, &indexes, priority);
        assert_eq!(files.iter().map(|file| file.priority).collect::<Vec<_>>(), [Skip, Skip, Normal]);
        assert_eq!(wanted_bytes(&files), 100);
    }

    #[test]
    fn a_file_and_a_folder_with_the_same_name_stay_separate_rows() {
        let nodes = open(&files(&[("minta/1", Normal), ("minta", Normal), ("minta", Normal)]));
        assert_eq!(nodes.iter().filter(|node| node.name == "minta").map(|node| &node.path).collect::<HashSet<_>>().len(), 3);
    }

    #[test]
    fn closing_a_folder_hides_its_whole_subtree_and_nothing_else() {
        assert_eq!(names(&mixed(), "a/"), ["a", "b"]);
        assert_eq!(names(&mixed(), "a/x/"), ["a", "x", "3", "b"]);
        assert_eq!(names(&mixed(), ""), ["a", "x", "1", "2", "3", "b"]);
    }
    #[test]
    fn contents_leave_out_the_top_folder_and_start_closed() {
        let rows = |tree: &FileTree| tree.nodes().iter().map(|node| (node.name.clone(), node.depth)).collect::<Vec<_>>();
        let row = |name: &str, depth| (name.to_owned(), depth);
        let mut tree = FileTree::new(files(&[("m/a/x/1", Normal), ("m/a/2", Normal), ("m/3", Normal)]));
        assert_eq!(rows(&tree), [row("a", 0), row("3", 0)]);
        tree.fold("m/a/");
        assert_eq!(rows(&tree), [row("a", 0), row("x", 1), row("2", 1), row("3", 0)]);
        assert_eq!(rows(&FileTree::new(files(&[("1", Normal)]))), [row("1", 0)]);
        assert_eq!(rows(&FileTree::new(mixed())), [row("a", 0), row("b", 0)]);
        assert!(FileTree::new(Vec::new()).nodes().is_empty());
    }

    #[test]
    fn a_refresh_keeps_the_opened_folders_and_a_late_file_list_starts_closed() {
        let names = |tree: &FileTree| tree.nodes().iter().map(|node| node.name.clone()).collect::<Vec<_>>();
        let mut tree = FileTree::default();
        tree.replace(files(&[("m/a/1", Normal), ("m/b/2", Normal)]));
        assert_eq!(names(&tree), ["a", "b"]);
        tree.fold("m/a/");
        tree.replace(files(&[("m/a/1", High), ("m/b/2", Normal)]));
        assert_eq!(names(&tree), ["a", "1", "b"]);
    }
}
