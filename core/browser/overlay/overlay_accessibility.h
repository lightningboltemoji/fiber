#ifndef FIBER_BROWSER_OVERLAY_OVERLAY_ACCESSIBILITY_H_
#define FIBER_BROWSER_OVERLAY_OVERLAY_ACCESSIBILITY_H_

#include <stdint.h>

#include <map>

#include "base/containers/span.h"
#include "base/functional/callback.h"
#include "base/memory/raw_ptr.h"
#include "fiber/frontend/fiber_ui.h"
#include "ui/gfx/native_ui_types.h"

namespace views {
class View;
}

namespace fiber {

// Tells screen readers of the UI, which has no views of its own, beside the
// window's pages.
class OverlayAccessibility {
 public:
  using PressCallback =
      base::RepeatingCallback<void(uint64_t node, bool is_right_button)>;

  // `contents` has the pages in it, and outlives this. `press` runs after what
  // asked for it is done.
  OverlayAccessibility(views::View* contents, PressCallback press);
  OverlayAccessibility(const OverlayAccessibility&) = delete;
  OverlayAccessibility& operator=(const OverlayAccessibility&) = delete;
  ~OverlayAccessibility();

  // Whether anything's listening.
  static bool IsOn();

  void Update(base::span<const FiberUiNode> nodes, bool has_focus);

 private:
  class Node;

  Node* Place(const FiberUiNode& node, Node* parent, size_t index);
  gfx::NativeViewAccessible GetFocus() const;

  const PressCallback press_;
  // What the nodes are in.
  raw_ptr<views::View> view_;
  raw_ptr<Node> root_;
  std::map<uint64_t, raw_ptr<Node>> nodes_;
  // 0 while the UI doesn't have the keyboard.
  uint64_t focused_ = 0;
};

}  // namespace fiber

#endif  // FIBER_BROWSER_OVERLAY_OVERLAY_ACCESSIBILITY_H_
