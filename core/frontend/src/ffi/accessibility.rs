use std::ffi::{CString, c_char, c_int};

use super::{FiberUi, FiberUiPanel};
use crate::accessibility::{Node, Role};

/// What was told last, and what it points to.
#[derive(Default)]
pub struct Told {
    nodes: Vec<Node>,
    texts: Vec<[CString; 2]>,
    lent: Vec<FiberUiNode>,
}

#[repr(C)]
pub struct FiberUiNode {
    id: u64,
    parent: c_int,
    role: Role,
    name: *const c_char,
    value: *const c_char,
    rect: FiberUiPanel,
    selection_start: c_int,
    selection_end: c_int,
    selected: bool,
    checked: bool,
    focused: bool,
}

#[unsafe(no_mangle)]
pub extern "C" fn fiber_ui_nodes(ui: &mut FiberUi, nodes: &mut *const FiberUiNode) -> usize {
    ui.host.catch_up();
    let told = &mut ui.told;
    told.nodes = ui.host.accessibility();
    let text = |text: &str| CString::new(text.replace('\0', "")).unwrap_or_default();
    told.texts = told.nodes.iter().map(|node| [text(&node.name), text(&node.value)]).collect();
    let selection = ui.host.rt.state.text_selection();
    let lent = |(node, [name, value]): (&Node, &[CString; 2])| {
        let selection = selection.filter(|_| node.focused && node.role == Role::Field);
        let (start, end) =
            selection.map_or((-1, -1), |(start, end)| (start as c_int, end as c_int));
        FiberUiNode {
            id: node.id,
            parent: node.parent.map_or(-1, |parent| parent as c_int),
            role: node.role,
            name: name.as_ptr(),
            value: value.as_ptr(),
            rect: FiberUiPanel::new(node.rect, 0., 1.),
            selection_start: start,
            selection_end: end,
            selected: node.selected,
            checked: node.checked,
            focused: node.focused,
        }
    };
    told.lent = told.nodes.iter().zip(&told.texts).map(lent).collect();
    *nodes = told.lent.as_ptr();
    told.lent.len()
}

#[unsafe(no_mangle)]
pub extern "C" fn fiber_ui_press_node(ui: &mut FiberUi, id: u64, is_right_button: bool) {
    if let Some(node) = ui.told.nodes.iter().find(|node| node.id == id) {
        let [x, y, w, h] = node.rect;
        let (x, y) = (x + w / 2., y + h / 2.);
        ui.host.pointer_move(x, y);
        for is_down in [true, false] {
            match (is_right_button, is_down) {
                (true, _) => ui.host.right_button(is_down, x, y),
                (_, true) => ui.host.pointer_down(x, y),
                (_, false) => ui.host.pointer_up(x, y),
            };
        }
    }
}
