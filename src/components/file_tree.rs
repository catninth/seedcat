use logic::columns::FILE_PRIORITIES;
use logic::file_nodes::{Checked, FileNode, FileTree, toggled_priority, wanted_indexes};
use logic::format;
use model::FilePriority;
use ui::{Align, Cursor, Frame, Role, SystemIcon, Tint, column, drawing, icon, row, spacer, text};

use crate::app::{App, Popup};
use crate::components::controls::{checkbox, number_text, progress};
use crate::components::data_table::{HEADER_HEIGHT, header_row};
use crate::components::virtual_rows::VirtualRows;
use crate::components::{View, icons};

const ICON_SIZE: f32 = 16.0;
const SIZE_WIDTH: f32 = 84.0;
const PRIORITY_WIDTH: f32 = 116.0;
const INDENT: f32 = 18.0;

#[derive(Clone, Copy, PartialEq)]
pub enum FileList {
    Details,
    Added,
}

impl FileList {
    fn name(self) -> &'static str {
        match self {
            Self::Details => "files",
            Self::Added => "added_files",
        }
    }

    fn row_height(self) -> f32 {
        match self {
            Self::Details => 36.0,
            Self::Added => 28.0,
        }
    }

    pub fn height_of(self, rows: usize) -> f32 {
        HEADER_HEIGHT + self.row_height() * rows as f32
    }

    fn tree(self, app: &mut App) -> Option<&mut FileTree> {
        match self {
            Self::Details => app.details.files_mut(),
            Self::Added => app.add_form().map(|form| &mut form.files),
        }
    }

    fn set_priority(self, app: &mut App, indexes: Vec<u32>, priority: FilePriority) {
        match self {
            Self::Details => app.set_file_priorities(indexes, priority),
            Self::Added => app.add_form().into_iter().for_each(|form| form.files.set_priority(&indexes, priority)),
        }
    }
}

fn priority_label(node: &FileNode) -> &'static str {
    let priority = node.totals.priority.filter(|_| node.totals.checked != Checked::No);
    let shown = if node.totals.checked == Checked::No { Some(FilePriority::Normal) } else { priority };
    shown.and_then(|shown| FILE_PRIORITIES.iter().find(|(value, _)| *value == shown)).map_or("Vegyes", |(_, label)| label)
}

pub fn file_tree(frame: &Frame, list: FileList, tree: &FileTree) -> View {
    let detailed = list == FileList::Details;
    let scroll = frame.scroll(list.name());
    let width = scroll.viewport.width.max(if detailed { 560.0 } else { 360.0 });
    let progress_width = width * 0.2;
    let name_width = width - SIZE_WIDTH - if detailed { progress_width + PRIORITY_WIDTH } else { 0.0 };
    let title = |title: &'static str, width: f32, side: f32| row().width(width).padding(0.0, side).child(text(title)).role(Role::ColumnHeader).label(title);
    let header = header_row(width)
        .child(title(if detailed { "Fájl" } else { "Név" }, name_width, 14.0))
        .child(title("Méret", SIZE_WIDTH, 8.0).justify(ui::Justify::End))
        .when(detailed, |header| header.child(title("Készültség", progress_width, 8.0)).child(title("Prioritás", PRIORITY_WIDTH, 8.0)));
    let build = |index: usize| {
        let node = &tree.nodes()[index];
        let skipped = node.totals.checked == Checked::No;
        let left = 12.0 + node.depth as f32 * INDENT + if node.folder { 0.0 } else { 30.0 };
        let fold = |path: String| {
            let open = tree.is_open(node);
            let arrow = row().padding(4.0, 4.0).radius(6.0).child(icon(icons::EXPAND, 15.0).turned(open));
            arrow.role(Role::Button).label(node.name.clone()).expanded(open).focusable().cursor(Cursor::Hand).on_click(move |app, _| list.tree(app).into_iter().for_each(|tree| tree.fold(&path)))
        };
        let (indexes, priority) = toggled_priority(tree.files(), node);
        let check = checkbox(node.totals.checked, format!("{} letöltése", node.name), move |app, _| list.set_priority(app, indexes.clone(), priority));
        let name = text(node.name.clone()).when(node.folder, |name| name.weight(600)).when(skipped, |name| name.muted());
        let name = row().gap(7.0).width(name_width).edges(left, 0.0, 8.0, 0.0).children(node.folder.then(|| fold(node.path.clone()))).child(check).child(if detailed { drawn_icon(node) } else { windows_icon(node) }).child(name.grow());
        let done = || {
            let done = row().gap(8.0).width(progress_width).padding(0.0, 8.0);
            if skipped { done.child(text("Kihagyva").muted()) } else { done.child(progress(node.totals.progress, Tint::Down)).child(number_text(format::percent(node.totals.progress)).width(46.0)) }
        };
        let line = row().align(Align::Stretch).width(width).height(list.row_height()).when(detailed, |line| line.line_bottom()).hover(Tint::Background).tabular().role(Role::Row).row_index(index + 1).key(&node.path);
        line.child(name)
            .child(row().width(SIZE_WIDTH).padding(0.0, 8.0).justify(ui::Justify::End).child(text(format::bytes(node.totals.size_bytes))))
            .when(detailed, |line| line.child(done()).child(row().width(PRIORITY_WIDTH).padding(0.0, 8.0).child(priority_choice(tree, node, skipped).grow())))
    };
    let whole = column().scroll_both().id(list.name()).role(Role::Grid).label("Fájlok").rows(tree.nodes().len() + 1).focusable().without_ring().child(header);
    VirtualRows::new(scroll, tree.nodes().len(), list.row_height()).fill(whole, build)
}

fn picture_of(node: &FileNode) -> &'static str {
    if node.folder { icons::FOLDER } else { icons::FILE }
}

fn drawn_icon(node: &FileNode) -> View {
    icon(picture_of(node), ICON_SIZE).muted()
}

fn windows_icon(node: &FileNode) -> View {
    let system = if node.folder { SystemIcon::Folder } else { SystemIcon::of_file(&node.name) };
    let fallback = picture_of(node);
    drawing(ICON_SIZE, ICON_SIZE, move |canvas, rect| {
        if !canvas.system_icon(&system, rect) {
            canvas.icon(fallback, rect, false, Tint::Muted);
        }
    })
}

fn priority_choice(tree: &FileTree, node: &FileNode, skipped: bool) -> View {
    let indexes = wanted_indexes(tree.files(), node);
    let current = node.totals.priority;
    let arrow = icon(icons::EXPAND, 12.0).turned(true).muted();
    let field = row().height(28.0).edges(8.0, 0.0, 6.0, 0.0).border(1.0, Tint::Line).radius(7.0).background(Tint::Surface).hover(Tint::Sunken).child(text(priority_label(node))).child(spacer()).child(arrow);
    let field = field.role(Role::Combo).label(format!("{} prioritása", node.name)).value(priority_label(node)).focusable().cursor(Cursor::Hand).disabled(skipped);
    field.on_click(move |app: &mut App, context| app.popup = Some(Popup::FilePriority { indexes: indexes.clone(), current, position: context.below() }))
}
