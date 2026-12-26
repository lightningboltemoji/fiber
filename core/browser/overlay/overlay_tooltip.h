#ifndef FIBER_BROWSER_OVERLAY_OVERLAY_TOOLTIP_H_
#define FIBER_BROWSER_OVERLAY_OVERLAY_TOOLTIP_H_

#include <memory>

namespace views::corewm {
class Tooltip;
}

namespace fiber {

// For what pages have tooltips on, looking as Rune's do on the UI (HelpLook).
// They're windows of their own, for an extension's popup is over the UI.
std::unique_ptr<views::corewm::Tooltip> CreateTooltip();

}  // namespace fiber

#endif  // FIBER_BROWSER_OVERLAY_OVERLAY_TOOLTIP_H_
