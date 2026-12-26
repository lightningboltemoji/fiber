#ifndef FIBER_BROWSER_CONTEXT_MENU_MENU_ITEMS_H_
#define FIBER_BROWSER_CONTEXT_MENU_MENU_ITEMS_H_

#include <stddef.h>

#include <optional>
#include <string>
#include <vector>

#include "base/functional/function_ref.h"
#include "base/memory/weak_ptr.h"

namespace ui {
class MenuModel;
}

namespace fiber {

struct MenuItem {
  enum class Kind { kCommand, kSubmenu, kSeparator };

  Kind kind = Kind::kCommand;
  // Identifies it to its MenuItems, submenus' items included. A separator has
  // neither this nor what follows.
  int id = -1;
  int command_id = -1;
  std::u16string title;
  bool enabled = false;
  bool checked = false;
  std::vector<MenuItem> submenu;
};

// What Fiber's UI shows of a menu of Chrome's, which can go away meanwhile.
class MenuItems {
 public:
  // Only the items whose command `is_shown` is true for.
  MenuItems(ui::MenuModel* model,
            base::FunctionRef<bool(int command_id)> is_shown);
  // All that are visible.
  explicit MenuItems(ui::MenuModel* model);
  MenuItems(const MenuItems&) = delete;
  MenuItems& operator=(const MenuItems&) = delete;
  ~MenuItems();

  const std::vector<MenuItem>& items() const { return items_; }

  // Does what the item with that ID does, which may delete this. Nothing for an
  // ID that isn't one's.
  void Activate(int id, int event_flags) const;
  std::optional<int> FindCommand(int command_id) const;

 private:
  struct Source {
    base::WeakPtr<ui::MenuModel> model;
    size_t index;
  };

  std::vector<MenuItem> ItemsFromModel(
      ui::MenuModel* model,
      base::FunctionRef<bool(int command_id)> is_shown);

  // By the items' IDs.
  std::vector<Source> sources_;
  std::vector<MenuItem> items_;
};

}  // namespace fiber

#endif  // FIBER_BROWSER_CONTEXT_MENU_MENU_ITEMS_H_
