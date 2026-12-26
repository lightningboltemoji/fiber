//! The UI in a window of its own, with Rune's tools: `preview --scene tabs --snap a.png --tree
//! a.json`, `--script`, `--video`.

use fiber_ui::{
    omnibar::{Part, RichText, Suggestion},
    sample,
    ui::{Ui, view},
};
use rune::AppSpec;

const SIZE: (f32, f32) = (1280., 800.);

fn suggestions(ui: &mut Ui) {
    ui.omnibar.set("wiki", (4, 4));
    ui.omnibar.selected = Some((0, Part::Row));
    ui.omnibar.suggestions = [(0, "Wikipedia", "wikipedia.org"), (2, "wiki", "Google Search")]
        .map(|(kind, contents, detail)| Suggestion {
            kind,
            contents: RichText::new(contents.into(), [(0..4, 2)]),
            detail: RichText::new(detail.into(), []),
            header: String::new(),
            keyword: String::new(),
            actions: vec![],
            favicon: None,
            is_removable: false,
            hidden: false,
        })
        .into();
}

fn tabs(ui: &mut Ui) {
    ui.omnibar.open = false;
    ui.tabs.set_size(SIZE);
    sample::tabs(ui, 9);
    ui.tabs.set_downloads(sample::downloads());
    ui.tabs.set_open(true);
}

fn main() {
    rune::run(AppSpec::<Ui> {
        scenes: &[("suggestions", suggestions), ("tabs", tabs)],
        ..AppSpec::new("Fiber", SIZE, Ui::default, view)
    });
}
