#ifndef FIBER_BROWSER_OVERLAY_OVERLAY_TOOLTIP_H_
#define FIBER_BROWSER_OVERLAY_OVERLAY_TOOLTIP_H_

#include <memory>

namespace views::corewm {
class Tooltip;
}

namespace fiber {

// Chromium's tooltip, looking as Rune's do on the UI (HelpLook).
std::unique_ptr<views::corewm::Tooltip> CreateTooltip();

}  // namespace fiber

#endif  // FIBER_BROWSER_OVERLAY_OVERLAY_TOOLTIP_H_
