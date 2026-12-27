use std::collections::{HashMap, HashSet};

use accesskit::{Action, ActionData, ActionRequest, Invalid, Live, Node as AccessNode, NodeId, Rect as Bounds, Role as AccessRole, SortDirection, Toggled, TreeId, TreeInfo, TreeUpdate};

use crate::input::{Key, KeyCode};
use crate::layout::Item;
use crate::node::{Content, Id, Role, Toggle};
use crate::ui::Ui;

const ROOT: NodeId = NodeId(0);

fn role<S>(item: &Item<S>) -> Option<AccessRole> {
    Some(match item.access.role {
        Role::None => match item.content {
            Content::Text(_) => AccessRole::Label,
            _ if item.behaviour.focusable => AccessRole::GenericContainer,
            _ => return None,
        },
        Role::Button => AccessRole::Button,
        Role::Checkbox => AccessRole::CheckBox,
        Role::Switch => AccessRole::Switch,
        Role::Tab => AccessRole::Tab,
        Role::TabPanel => AccessRole::TabPanel,
        Role::Group => AccessRole::Group,
        Role::Toolbar => AccessRole::Toolbar,
        Role::Navigation => AccessRole::Navigation,
        Role::Main => AccessRole::Main,
        Role::Region => AccessRole::Region,
        Role::Dialog => AccessRole::Dialog,
        Role::Menu => AccessRole::Menu,
        Role::Grid => AccessRole::Grid,
        Role::Row => AccessRole::Row,
        Role::Cell => AccessRole::GridCell,
        Role::ColumnHeader => AccessRole::ColumnHeader,
        Role::Heading => AccessRole::Heading,
        Role::Image => AccessRole::Image,
        Role::Slider => AccessRole::Slider,
        Role::Status => AccessRole::Status,
        Role::Alert => AccessRole::Alert,
        Role::Field => AccessRole::TextInput,
        Role::Combo => AccessRole::ComboBox,
        Role::List => AccessRole::List,
        Role::ListItem => AccessRole::ListItem,
        Role::Progress => AccessRole::ProgressIndicator,
    })
}

fn names_itself(role: Role) -> bool {
    matches!(role, Role::Button | Role::Checkbox | Role::Switch | Role::Tab | Role::Heading | Role::Combo | Role::Image)
}

fn gathered<S>(items: &[Item<S>], index: usize) -> String {
    let parts = items[index + 1..items[index].end].iter().filter_map(|item| match &item.content {
        Content::Text(text) => Some(text.text.as_ref()),
        _ => item.access.label.as_deref(),
    });
    parts.collect::<Vec<_>>().join(" ")
}

impl<S> Ui<S> {
    pub fn access_tree(&self, title: &str, scale: f32) -> TreeUpdate {
        let items = &self.items;
        let mut nodes: Vec<(NodeId, AccessNode)> = Vec::new();
        let mut children: HashMap<Id, Vec<NodeId>> = HashMap::new();
        let mut holders: Vec<(usize, Id, bool)> = Vec::new();
        let mut known = HashSet::from([ROOT.0]);
        for (index, item) in items.iter().enumerate() {
            while holders.pop_if(|(end, ..)| *end <= index).is_some() {}
            let (holder, named) = holders.last().map_or((ROOT.0, false), |(_, id, named)| (*id, *named));
            let Some(role) = role(item).filter(|_| !named) else { continue };
            if !known.insert(item.id) {
                continue;
            }
            children.entry(holder).or_default().push(NodeId(item.id));
            holders.push((item.end, item.id, names_itself(item.access.role)));
            nodes.push((NodeId(item.id), self.access_node(index, role, scale)));
        }
        for (id, node) in &mut nodes {
            node.set_children(children.remove(&id.0).unwrap_or_default());
        }
        let mut window = AccessNode::new(AccessRole::Window);
        window.set_label(title);
        window.set_children(children.remove(&ROOT.0).unwrap_or_default());
        nodes.push((ROOT, window));
        let focus = self.focus.filter(|focus| known.contains(focus)).map_or(ROOT, NodeId);
        TreeUpdate { nodes, tree: Some(TreeInfo::new(ROOT)), tree_id: TreeId::ROOT, focus }
    }

    fn access_node(&self, index: usize, role: AccessRole, scale: f32) -> AccessNode {
        let item = &self.items[index];
        let access = &item.access;
        let mut node = AccessNode::new(role);
        let edge = |value: f32| f64::from(value * scale);
        node.set_bounds(Bounds { x0: edge(item.rect.x), y0: edge(item.rect.y), x1: edge(item.rect.right()), y1: edge(item.rect.bottom()) });
        match &access.label {
            Some(label) => node.set_label(label.as_ref()),
            None if names_itself(access.role) => node.set_label(gathered(&self.items, index)),
            None => {}
        }
        match &item.content {
            Content::Text(text) if role == AccessRole::Label => node.set_value(text.text.as_ref()),
            Content::Text(text) if access.label.is_none() => node.set_label(text.text.as_ref()),
            Content::Field(field) => {
                node.set_value(field.text.as_ref());
                node.set_placeholder(field.placeholder);
                if field.read_only {
                    node.set_read_only();
                } else {
                    node.add_action(Action::SetValue);
                }
            }
            _ => {}
        }
        if let Some(value) = &access.value {
            node.set_value(value.as_ref());
        }
        if let Some(description) = access.description.as_ref().or(item.tooltip.as_ref()) {
            node.set_description(description.as_ref());
        }
        if let Some(toggled) = access.toggled {
            node.set_toggled(match toggled {
                Toggle::Off => Toggled::False,
                Toggle::Mixed => Toggled::Mixed,
                Toggle::On => Toggled::True,
            });
        }
        if let Some(selected) = access.selected {
            node.set_selected(selected);
        }
        if let Some(expanded) = access.expanded {
            node.set_expanded(expanded);
        }
        if let Some(rows) = access.rows {
            node.set_row_count(rows);
        }
        if let Some(row) = access.row {
            node.set_row_index(row);
        }
        if let Some(ascending) = access.ascending {
            node.set_sort_direction(if ascending { SortDirection::Ascending } else { SortDirection::Descending });
        }
        if access.invalid {
            node.set_invalid(Invalid::True);
        }
        if item.behaviour.modal.is_some() {
            node.set_modal();
        }
        if item.behaviour.disabled {
            node.set_disabled();
        } else {
            if item.behaviour.focusable {
                node.add_action(Action::Focus);
            }
            if item.handlers.click.is_some() || item.handlers.press.is_some() {
                node.add_action(Action::Click);
            }
        }
        match access.role {
            Role::Status => node.set_live(Live::Polite),
            Role::Alert => node.set_live(Live::Assertive),
            Role::Slider => {
                node.add_action(Action::Increment);
                node.add_action(Action::Decrement);
            }
            _ => {}
        }
        node
    }

    pub fn access_action(&mut self, state: &mut S, request: ActionRequest) {
        let Some(index) = self.find(request.target_node.0).filter(|index| !self.items[*index].behaviour.disabled) else { return };
        let press = |code| Key { code, shift: false, control: false, alt: false };
        match (request.action, request.data) {
            (Action::Click, _) => self.activate(state, index),
            (Action::Focus, _) => self.focus_item(state, Some(index)),
            (Action::SetValue, Some(ActionData::Value(text))) => self.change(state, index, text.into()),
            (step @ (Action::Increment | Action::Decrement), _) => {
                self.focus_item(state, Some(index));
                self.key(state, &press(if step == Action::Increment { KeyCode::Right } else { KeyCode::Left }));
            }
            _ => {}
        }
    }
}
