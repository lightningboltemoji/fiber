#include "fiber/browser/overlay/overlay_accessibility.h"

#include <memory>
#include <set>
#include <string>
#include <utility>
#include <vector>

#include "base/strings/utf_string_conversions.h"
#include "base/task/bind_post_task.h"
#include "ui/accessibility/ax_action_data.h"
#include "ui/accessibility/ax_enums.mojom.h"
#include "ui/accessibility/ax_mode.h"
#include "ui/accessibility/platform/ax_platform.h"
#include "ui/gfx/geometry/rect_conversions.h"
#include "ui/gfx/geometry/rect_f.h"
#include "ui/views/accessibility/ax_virtual_view.h"
#include "ui/views/accessibility/view_accessibility.h"
#include "ui/views/view.h"

namespace fiber {

namespace {

ax::mojom::Role ToRole(FiberUiRole role) {
  switch (role) {
    case FIBER_UI_ROLE_TEXT:
      return ax::mojom::Role::kStaticText;
    case FIBER_UI_ROLE_BUTTON:
      return ax::mojom::Role::kButton;
    case FIBER_UI_ROLE_FIELD:
    case FIBER_UI_ROLE_PASSWORD:
      return ax::mojom::Role::kTextField;
    case FIBER_UI_ROLE_LIST:
      return ax::mojom::Role::kListBox;
    case FIBER_UI_ROLE_OPTION:
      return ax::mojom::Role::kListBoxOption;
    case FIBER_UI_ROLE_DIALOG:
      return ax::mojom::Role::kDialog;
    case FIBER_UI_ROLE_MENU:
      return ax::mojom::Role::kMenu;
    case FIBER_UI_ROLE_MENU_ITEM:
      return ax::mojom::Role::kMenuItem;
    case FIBER_UI_ROLE_MENU_CHECK:
      return ax::mojom::Role::kMenuItemCheckBox;
    case FIBER_UI_ROLE_GROUP:
      return ax::mojom::Role::kGroup;
    case FIBER_UI_ROLE_CHECKBOX:
      return ax::mojom::Role::kCheckBox;
    case FIBER_UI_ROLE_STATUS:
      return ax::mojom::Role::kStatus;
  }
}

bool CanPress(FiberUiRole role) {
  return role == FIBER_UI_ROLE_BUTTON || role == FIBER_UI_ROLE_OPTION ||
         role == FIBER_UI_ROLE_MENU_ITEM || role == FIBER_UI_ROLE_MENU_CHECK ||
         role == FIBER_UI_ROLE_CHECKBOX;
}

bool CanFocus(FiberUiRole role) {
  return CanPress(role) || role == FIBER_UI_ROLE_FIELD ||
         role == FIBER_UI_ROLE_PASSWORD || role == FIBER_UI_ROLE_DIALOG;
}

gfx::RectF RectOf(const FiberUiNode& node) {
  return gfx::RectF(node.rect.x, node.rect.y, node.rect.width,
                    node.rect.height);
}

void SetNameOf(views::ViewAccessibility& it, const std::u16string& name) {
  it.SetName(name, name.empty() ? ax::mojom::NameFrom::kAttributeExplicitlyEmpty
                                : ax::mojom::NameFrom::kAttribute);
}

}  // namespace

class OverlayAccessibility::Node : public views::AXVirtualView {
 public:
  Node(OverlayAccessibility* owner, uint64_t id) : owner_(owner), id_(id) {}

  // views::AXVirtualView:
  gfx::NativeViewAccessible GetFocus() const override {
    return owner_->GetFocus();
  }
  bool AccessibilityPerformAction(const ui::AXActionData& data) override {
    const bool is_menu = data.action == ax::mojom::Action::kShowContextMenu;
    if (!is_menu && data.action != ax::mojom::Action::kDoDefault) {
      return false;
    }
    owner_->press_.Run(id_, is_menu);
    return true;
  }

 private:
  const raw_ptr<OverlayAccessibility> owner_;
  const uint64_t id_;
};

OverlayAccessibility::OverlayAccessibility(views::View* contents,
                                           PressCallback press)
    : press_(base::BindPostTaskToCurrentDefault(std::move(press))) {
  auto view = std::make_unique<views::View>();
  view->SetCanProcessEventsWithinSubtree(false);
  view->GetViewAccessibility().SetRole(ax::mojom::Role::kGroup);
  SetNameOf(view->GetViewAccessibility(), std::u16string());
  view_ = contents->AddChildView(std::move(view));
  auto root = std::make_unique<Node>(this, 0);
  root_ = root.get();
  root_->SetRole(ax::mojom::Role::kGroup);
  SetNameOf(*root_, std::u16string());
  view_->GetViewAccessibility().AddVirtualChildView(std::move(root));
}

OverlayAccessibility::~OverlayAccessibility() {
  nodes_.clear();
  root_ = nullptr;
  views::View* view = view_.ExtractAsDangling();
  view->parent()->RemoveChildViewT(view);
}

// static
bool OverlayAccessibility::IsOn() {
  return ui::AXPlatform::GetInstance().GetMode().has_mode(
      ui::AXMode::kNativeAPIs);
}

void OverlayAccessibility::Update(base::span<const FiberUiNode> nodes,
                                  bool has_focus) {
  // As big as what's in it, for the page beside it to be found by where it is.
  gfx::RectF all;
  std::set<uint64_t> ids;
  for (const FiberUiNode& node : nodes) {
    all.Union(RectOf(node));
    ids.insert(node.id);
  }
  const gfx::Rect bounds = gfx::ToEnclosingRect(all);
  view_->SetBoundsRect(bounds);
  root_->SetBounds(gfx::RectF(gfx::SizeF(bounds.size())));

  uint64_t focused = 0;
  std::vector<Node*> placed;
  std::map<Node*, size_t> counts;
  for (const FiberUiNode& node : nodes) {
    Node* parent = node.parent < 0 ? root_.get() : placed[node.parent];
    placed.push_back(Place(node, parent, counts[parent]++));
    if (node.focused && has_focus) {
      focused = node.id;
    }
  }

  // Each on its own, as what was in one that's gone may not be.
  std::vector<std::unique_ptr<views::AXVirtualView>> gone;
  std::erase_if(nodes_, [&](const auto& it) {
    const bool is_gone = !ids.contains(it.first);
    if (is_gone) {
      gone.push_back(it.second->RemoveFromParentView());
    }
    return is_gone;
  });

  if (std::exchange(focused_, focused) != focused && focused) {
    nodes_[focused]->NotifyEvent(ax::mojom::Event::kFocus, true);
  }
}

OverlayAccessibility::Node* OverlayAccessibility::Place(const FiberUiNode& node,
                                                        Node* parent,
                                                        size_t index) {
  raw_ptr<Node>& it = nodes_[node.id];
  if (!it) {
    auto view = std::make_unique<Node>(this, node.id);
    it = view.get();
    it->SetRole(ToRole(node.role));
    parent->AddChildViewAt(std::move(view), index);
    it->ForceSetIsFocusable(CanFocus(node.role));
    it->SetIsEditable(node.role == FIBER_UI_ROLE_FIELD ||
                      node.role == FIBER_UI_ROLE_PASSWORD);
    it->SetIsProtected(node.role == FIBER_UI_ROLE_PASSWORD);
    if (CanPress(node.role)) {
      it->SetDefaultActionVerb(ax::mojom::DefaultActionVerb::kPress);
    }
  } else if (it->virtual_parent_view() != parent) {
    parent->AddChildViewAt(it->RemoveFromParentView(), index);
  } else {
    parent->ReorderChildView(it, index);
  }
  const std::u16string name = base::UTF8ToUTF16(node.name);
  if (node.role == FIBER_UI_ROLE_STATUS && it->GetCachedName() != name) {
    view_->GetViewAccessibility().AnnounceAlert(name);
  }
  SetNameOf(*it, name);
  it->SetBounds(RectOf(node) - view_->bounds().OffsetFromOrigin());
  if (node.role == FIBER_UI_ROLE_FIELD) {
    it->SetValue(std::string(node.value));
  }
  if (node.selection_start >= 0) {
    it->SetTextSelStart(node.selection_start);
    it->SetTextSelEnd(node.selection_end);
  }
  if (node.role == FIBER_UI_ROLE_OPTION) {
    it->SetIsSelected(node.selected);
  }
  if (node.role == FIBER_UI_ROLE_MENU_CHECK ||
      node.role == FIBER_UI_ROLE_CHECKBOX) {
    it->SetCheckedState(node.checked ? ax::mojom::CheckedState::kTrue
                                     : ax::mojom::CheckedState::kFalse);
  }
  return it;
}

gfx::NativeViewAccessible OverlayAccessibility::GetFocus() const {
  auto it = nodes_.find(focused_);
  return it != nodes_.end() ? it->second->GetNativeObject()
                            : gfx::NativeViewAccessible();
}

}  // namespace fiber
