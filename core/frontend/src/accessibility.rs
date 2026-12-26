//! What screen readers are told of the UI, out of all that Rune knows of it.

use std::collections::HashMap;

use rune::{
    El,
    rune_a11y::{self, Affine, NodeId, TreeUpdate},
};

use crate::ui::Ui;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub enum Role {
    Text,
    Button,
    Field,
    Password,
    List,
    Option,
    Dialog,
    Menu,
    MenuItem,
    MenuCheck,
    Group,
    /// Read out as it comes, and as its name changes.
    Status,
    Checkbox,
}

#[derive(Clone, Debug)]
pub struct Node {
    pub id: u64,
    /// Of an earlier one.
    pub parent: Option<usize>,
    pub role: Role,
    pub name: String,
    /// A field's text, unless it's a password.
    pub value: String,
    pub rect: [f32; 4],
    pub selected: bool,
    pub checked: bool,
    /// Has the keyboard, once the UI has.
    pub focused: bool,
}

/// Whether one of a list is what's chosen, and also what the keys are on.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Selected {
    No,
    Yes,
    WithKeys,
}

/// `row` as one of a list, called `name`.
pub fn option(row: El, name: impl Into<String>, selected: Selected) -> El {
    let row = row.role("option").label(name).a11y_selected(selected != Selected::No);
    if selected == Selected::WithKeys { row.a11y_focused() } else { row }
}

/// `parts`, but for the empty ones, as one name.
pub fn joined(parts: &[&str]) -> String {
    let parts: Vec<_> = parts.iter().filter(|part| !part.is_empty()).copied().collect();
    parts.join(", ")
}

fn role(node: &rune_a11y::Node) -> Option<Role> {
    let has_name = node.label().is_some_and(|name| !name.is_empty());
    Some(match node.role() {
        rune_a11y::Role::Label => Role::Text,
        rune_a11y::Role::TextInput => Role::Field,
        rune_a11y::Role::PasswordInput => Role::Password,
        rune_a11y::Role::ListBox => Role::List,
        rune_a11y::Role::ListBoxOption => Role::Option,
        rune_a11y::Role::Dialog => Role::Dialog,
        rune_a11y::Role::Menu => Role::Menu,
        rune_a11y::Role::MenuItem => Role::MenuItem,
        rune_a11y::Role::MenuItemCheckBox => Role::MenuCheck,
        rune_a11y::Role::CheckBox => Role::Checkbox,
        rune_a11y::Role::Button | rune_a11y::Role::DefaultButton if has_name => Role::Button,
        rune_a11y::Role::Group if has_name => Role::Group,
        rune_a11y::Role::Status if has_name => Role::Status,
        // What's only there to look good, or to take clicks.
        _ => return None,
    })
}

type Known<'a> = HashMap<NodeId, &'a rune_a11y::Node>;

/// `space` is where the coordinates of what it's in are.
fn add(id: NodeId, parent: Option<usize>, space: Affine, known: &Known, nodes: &mut Vec<Node>) {
    let Some(node) = known.get(&id) else {
        return;
    };
    let mut around = parent;
    let space = node.transform().map_or(space, |own| space * *own);
    if let Some(role) = role(node) {
        let text = |text: Option<&str>| text.unwrap_or_default().to_owned();
        let is_text = role == Role::Text;
        let says_it = parent.is_some_and(|parent| {
            !matches!(nodes[parent].role, Role::List | Role::Dialog | Role::Menu)
        });
        let name = text(if is_text { node.value() } else { node.label() });
        if is_text && (says_it || name.is_empty()) {
            return;
        }
        around = Some(nodes.len());
        nodes.push(Node {
            id: id.0,
            parent,
            role,
            name,
            value: if role == Role::Field { text(node.value()) } else { String::new() },
            rect: node.bounds().map_or([0.; 4], |bounds| {
                let bounds = space.transform_rect_bbox(bounds);
                [bounds.x0, bounds.y0, bounds.width(), bounds.height()].map(|it| it as f32)
            }),
            selected: node.is_selected() == Some(true),
            checked: node.toggled() == Some(rune_a11y::Toggled::True),
            focused: false,
        });
    }
    for child in node.children() {
        add(*child, around, space, known, nodes);
    }
}

/// Each after the one it's in.
pub fn nodes(tree: &TreeUpdate) -> Vec<Node> {
    let known: Known = tree.nodes.iter().map(|(id, node)| (*id, node)).collect();
    let mut nodes = vec![];
    if let Some(tree) = &tree.tree {
        // Its own transform is the screen's scale.
        let children = known.get(&tree.root).map_or(&[][..], |root| root.children());
        for child in children {
            add(*child, None, Affine::IDENTITY, &known, &mut nodes);
        }
    }
    let is_at = |id: NodeId| nodes.iter().position(|node| node.id == id.0);
    // Without one, the keys are the last dialog's.
    let is_dialog = |node: &Node| matches!(node.role, Role::Dialog | Role::Menu);
    let focused = is_at(tree.focus).or_else(|| nodes.iter().rposition(is_dialog));
    if let Some(focused) = focused {
        nodes[focused].focused = true;
    }
    nodes
}

impl Ui {
    /// The selection in the field that has the keyboard, in UTF-16 units.
    pub fn text_selection(&self) -> Option<(usize, usize)> {
        let field = self.typed_in()?;
        let at = |byte: usize| field.text[..byte].encode_utf16().count();
        Some((at(field.anchor), at(field.focus)))
    }

    /// In UTF-16 units too.
    pub fn select_text(&mut self, start: usize, end: usize) {
        if let Some(field) = self.typed_in_mut() {
            let text = field.text.to_string();
            let byte = |at: usize| {
                let mut units = 0;
                let before = |c: &char| {
                    units += c.len_utf16();
                    units <= at
                };
                text.chars().take_while(before).map(char::len_utf8).sum::<usize>()
            };
            field.set_selection(byte(start), byte(end));
        }
    }
}
