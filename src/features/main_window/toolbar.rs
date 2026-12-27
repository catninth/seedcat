use logic::commands::Action;
use ui::{Align, Context, Frame, Justify, Role, icon, input, row, text};

use crate::app::{App, TorrentMenu, TorrentQuestion};
use crate::components::controls::{Look, button, icon_button};
use crate::components::{View, icons};

const SHOWS_WORDS_ABOVE: f32 = 1240.0;

pub fn view(app: &App, frame: &Frame, narrow: bool) -> View {
    let none = app.selected_ids().is_empty();
    let with_words = frame.size.width > SHOWS_WORDS_ABOVE;
    let tool = |picture: &'static str, label: &'static str, word: &'static str, enabled: bool| {
        let tool = if with_words && !word.is_empty() { button(Look::Ghost, [icon(picture, 18.0), text(word)]).padding(0.0, 14.0) } else { icon_button(picture, 18.0, label) };
        tool.label(label).tooltip(label).disabled(!enabled)
    };
    let menu = |menu: TorrentMenu| move |app: &mut App, context: &mut Context| app.open_menu(menu, context.below());
    let tools = [
        tool(icons::START, "Indítás", "Indítás", app.can(Action::Start)).on_click(|app, _| app.start_selected(false)),
        tool(icons::STOP, "Leállítás", "Leállítás", app.can(Action::Pause)).on_click(|app, _| app.pause_selected()),
        tool(icons::PRIORITY, "Prioritás", "Prioritás", !none).on_click(menu(TorrentMenu::Priority)),
        tool(icons::LABEL, "Címke", "Címke", !none).on_click(menu(TorrentMenu::Labels)),
        tool(icons::REORDER, "Mozgatás a sorban", "Sorrend", app.can(Action::MoveInQueue)).on_click(menu(TorrentMenu::Queue)),
        tool(icons::LIMIT, "Sebességkorlát", "Korlát", !none).on_click(|app, _| app.question(TorrentQuestion::Limits)),
        tool(icons::TRASH, "Eltávolítás a listából", "Eltávolítás", !none).tooltip("Eltávolítás a listából (Del)").on_click(|app, _| app.question(TorrentQuestion::Remove { trash_data: false })),
        tool(icons::MORE, "További műveletek", "", !none).tooltip("További műveletek (Shift+F10)").on_click(menu(TorrentMenu::Actions)),
    ];
    let toggle = || icon_button(icons::MENU, 18.0, "Szűrők és eszközök").on_click(|app, _| app.sidebar_open = !app.sidebar_open);
    let toolbar = row().wrap().gap(4.0).shrink().role(Role::Toolbar).label("A kijelölt torrentek műveletei").children(tools);
    let bar = row().wrap().rigid().align(Align::Center).gap(6.0).padding(11.0, 14.0).line_bottom();
    bar.children(narrow.then(toggle)).child(toolbar).child(row().grow().basis(200.0).justify(Justify::End).child(search(app)))
}

fn search(app: &App) -> View {
    let clear = || {
        icon_button(icons::CLOSE, 16.0, "Keresés törlése").width(34.0).height(34.0).inset(None, Some(2.0), Some(2.0), None).on_click(|app, context| {
            app.search.clear();
            app.refresh();
            context.focus("search");
        })
    };
    let field = input(app.search.clone()).id("search").grow().height(38.0).edges(36.0, 0.0, 38.0, 0.0).border(1.0, ui::Tint::Edge).radius(9.0).background(ui::Tint::Surface);
    let field = field.label("Keresés név szerint").placeholder("Keresés (Ctrl+F)").on_change(|app: &mut App, _, text| {
        app.search = text;
        app.refresh();
    });
    let picture = icon(icons::SEARCH, 18.0).muted().inset(Some(11.0), Some(10.0), None, None);
    row().grow().max_width(280.0).child(field).child(picture).children((!app.search.is_empty()).then(clear))
}
