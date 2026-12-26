#include "fiber/browser/context_menu/menu_items.h"

#include <utility>

#include "base/strings/string_util.h"
#include "ui/base/models/menu_model.h"
#include "ui/gfx/text_utils.h"

namespace fiber {

MenuItems::MenuItems(ui::MenuModel* model,
                     base::FunctionRef<bool(int command_id)> is_shown)
    : items_(ItemsFromModel(model, is_shown)) {}

MenuItems::MenuItems(ui::MenuModel* model)
    : MenuItems(model, [](int command_id) { return true; }) {}

MenuItems::~MenuItems() = default;

std::vector<MenuItem> MenuItems::ItemsFromModel(
    ui::MenuModel* model,
    base::FunctionRef<bool(int command_id)> is_shown) {
  std::vector<MenuItem> items;
  // Separators only go between items that are shown, one at a time.
  bool separate = false;
  for (size_t index = 0; index < model->GetItemCount(); ++index) {
    if (!model->IsVisibleAt(index)) {
      continue;
    }
    const ui::MenuModel::ItemType type = model->GetTypeAt(index);
    if (type == ui::MenuModel::TYPE_SEPARATOR) {
      separate = !items.empty();
      continue;
    }
    MenuItem item{.command_id = model->GetCommandIdAt(index)};
    if (!is_shown(item.command_id)) {
      continue;
    }
    if (type == ui::MenuModel::TYPE_SUBMENU) {
      item.kind = MenuItem::Kind::kSubmenu;
      item.submenu = ItemsFromModel(model->GetSubmenuModelAt(index), is_shown);
      if (item.submenu.empty()) {
        continue;
      }
    }
    if (std::exchange(separate, false)) {
      items.push_back({.kind = MenuItem::Kind::kSeparator});
    }
    item.id = static_cast<int>(sources_.size());
    sources_.push_back({model->AsWeakPtr(), index});
    item.title = model->GetLabelAt(index);
    if (model->MayHaveMnemonicsAt(index)) {
      item.title = gfx::RemoveAccelerator(item.title);
      base::ReplaceSubstringsAfterOffset(&item.title, 0, u"...", u"…");
    }
    item.enabled = model->IsEnabledAt(index);
    item.checked = model->IsItemCheckedAt(index);
    items.push_back(std::move(item));
  }
  return items;
}

void MenuItems::Activate(int id, int event_flags) const {
  if (id < 0 || static_cast<size_t>(id) >= sources_.size()) {
    return;
  }
  const Source source = sources_[id];
  if (source.model) {
    source.model->ActivatedAt(source.index, event_flags);
  }
}

std::optional<int> MenuItems::FindCommand(int command_id) const {
  for (size_t id = 0; id < sources_.size(); ++id) {
    const Source& source = sources_[id];
    if (source.model &&
        source.model->GetCommandIdAt(source.index) == command_id) {
      return static_cast<int>(id);
    }
  }
  return std::nullopt;
}

}  // namespace fiber
