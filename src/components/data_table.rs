use logic::columns::Column;
use logic::sort_rows::{Sort, sort_rows};
use ui::{Align, Context, Cursor, Frame, Justify, Role, TextAlign, Tint, column, row, text};

use crate::app::App;
use crate::components::View;
use crate::components::virtual_rows::VirtualRows;

pub const HEADER_HEIGHT: f32 = 36.0;
const ROW_HEIGHT: f32 = 34.0;
const LEADING_WIDTH: f32 = 40.0;

pub struct Look {
    pub share: f32,
    pub at_end: bool,
}

pub fn header_row(width: f32) -> View {
    row().align(Align::Stretch).sticky().width(width).height(HEADER_HEIGHT).background(Tint::Surface).line_bottom().size(12.5).weight(600).muted().role(Role::Row).row_index(0)
}

pub fn sort_header(header: &'static str, at_end: bool, direction: Option<bool>, action: impl Fn(&mut App, &mut Context) + 'static) -> View {
    let cell = row().gap(3.0).padding(0.0, 8.0).justify(if at_end { Justify::End } else { Justify::Start }).child(text(header)).role(Role::ColumnHeader).label(header);
    let cell = cell.focusable().inner_ring().cursor(Cursor::Hand).on_click(action);
    match direction {
        Some(descending) => cell.tint(Tint::Ink).ascending(!descending).child(text(if descending { "↓" } else { "↑" })),
        None => cell,
    }
}

pub struct DataTable<'a, Row> {
    pub name: &'static str,
    pub label: &'static str,
    pub columns: &'a [Column<Row>],
    pub looks: &'a [Look],
    pub rows: &'a [Row],
    pub sort: &'a Option<Sort>,
    pub smallest: f32,
}

impl<Row: 'static> DataTable<'_, Row> {
    pub fn view(
        &self,
        frame: &Frame,
        choose_sort: fn(&mut App, Sort),
        cell: impl Fn(&Row, usize, String) -> View,
        leading: Option<&dyn Fn(&Row) -> View>,
    ) -> View {
        let scroll = frame.scroll(self.name);
        let width = scroll.viewport.width.max(self.smallest);
        let shared = width - if leading.is_some() { LEADING_WIDTH } else { 0.0 };
        let mut rows: Vec<&Row> = self.rows.iter().collect();
        if let Some(sort) = self.sort
            && let Some(column) = self.columns.iter().find(|column| column.id == sort.column)
        {
            sort_rows(&mut rows, |row| (column.sort_value)(row), sort.descending);
        }
        let headers = self.columns.iter().zip(self.looks).map(|(column, look)| {
            let direction = self.sort.as_ref().filter(|sort| sort.column == column.id).map(|sort| sort.descending);
            let next = Sort::toggled(self.sort.as_ref(), column.id);
            sort_header(column.header, look.at_end, direction, move |app, _| choose_sort(app, next.clone())).width(shared * look.share)
        });
        let header = header_row(width).when(leading.is_some(), |header| header.child(row().width(LEADING_WIDTH))).children(headers);
        let build = |index: usize| {
            let item = rows[index];
            let cells = self.columns.iter().enumerate().zip(self.looks).map(|((position, column), look)| {
                let content = cell(item, position, (column.text)(item)).shrink();
                row().width(shared * look.share).padding(0.0, 8.0).justify(if look.at_end { Justify::End } else { Justify::Start }).child(content).role(Role::Cell)
            });
            let line = row().align(Align::Stretch).width(width).height(ROW_HEIGHT).line_bottom().hover(Tint::Background).tabular().role(Role::Row).row_index(index + 1).key(index);
            line.children(leading.map(|leading| row().width(LEADING_WIDTH).edges(14.0, 0.0, 0.0, 0.0).child(leading(item)))).children(cells)
        };
        let list = column().scroll_both().grow().id(self.name).role(Role::Grid).label(self.label).rows(rows.len() + 1).focusable().without_ring().child(header);
        VirtualRows::new(scroll, rows.len(), ROW_HEIGHT).fill(list, build)
    }
}

pub fn table_text(content: String) -> View {
    text(content).text_align(TextAlign::Start)
}
