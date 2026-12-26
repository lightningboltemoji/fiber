#ifndef FIBER_BROWSER_WINDOW_WINDOW_SHORTCUTS_LINUX_H_
#define FIBER_BROWSER_WINDOW_WINDOW_SHORTCUTS_LINUX_H_

#include <map>
#include <optional>

#include "base/memory/raw_ptr.h"
#include "ui/base/accelerators/accelerator.h"
#include "ui/views/controls/webview/unhandled_keyboard_event_handler.h"

namespace content {
enum class KeyboardEventProcessingResult;
}

namespace input {
struct NativeWebKeyboardEvent;
}

namespace views {
class FocusManager;
}

namespace fiber {

class FiberBrowserWindow;

// A window's keyboard shortcuts, which the main menu has on the Mac.
class WindowShortcuts : public ui::AcceleratorTarget {
 public:
  // Both outlive this.
  WindowShortcuts(FiberBrowserWindow* window,
                  views::FocusManager* focus_manager);
  WindowShortcuts(const WindowShortcuts&) = delete;
  WindowShortcuts& operator=(const WindowShortcuts&) = delete;
  ~WindowShortcuts() override;

  // Chrome's command that it's for, if any.
  std::optional<int> CommandFor(const ui::Accelerator& accelerator) const;

  // See WindowUI's.
  content::KeyboardEventProcessingResult PreHandleKeyboardEvent(
      const input::NativeWebKeyboardEvent& event);
  bool HandleKeyboardEvent(const input::NativeWebKeyboardEvent& event);
  bool GetAcceleratorForCommandId(int command_id,
                                  ui::Accelerator* accelerator) const;

  // ui::AcceleratorTarget:
  bool AcceleratorPressed(const ui::Accelerator& accelerator) override;
  bool CanHandleAccelerators() const override;

 private:
  // Whether pages don't get it, as it's Fiber's.
  bool IsKeptFromPages(const ui::Accelerator& accelerator) const;

  const raw_ptr<FiberBrowserWindow> window_;
  const raw_ptr<views::FocusManager> focus_manager_;
  std::map<ui::Accelerator, int> accelerators_;
  views::UnhandledKeyboardEventHandler unhandled_keyboard_event_handler_;
};

}  // namespace fiber

#endif  // FIBER_BROWSER_WINDOW_WINDOW_SHORTCUTS_LINUX_H_
