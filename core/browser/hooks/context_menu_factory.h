#ifndef FIBER_BROWSER_HOOKS_CONTEXT_MENU_FACTORY_H_
#define FIBER_BROWSER_HOOKS_CONTEXT_MENU_FACTORY_H_

#include <memory>

#include "build/build_config.h"
#include "content/public/browser/context_menu_params.h"

#if BUILDFLAG(IS_MAC)
class RenderViewContextMenuMac;
#else
class RenderViewContextMenu;
#endif

namespace content {
class RenderFrameHost;
class WebContents;
}  // namespace content

namespace fiber {

#if BUILDFLAG(IS_MAC)
using ContextMenuBase = RenderViewContextMenuMac;
#else
using ContextMenuBase = RenderViewContextMenu;
#endif

// Null unless `web_contents` is a tab in a Fiber window. Called from
// BuildMenu() of ChromeWebContentsViewDelegateViews, or on the Mac its -Mac.
std::unique_ptr<ContextMenuBase> CreateContextMenu(
    content::WebContents* web_contents,
    content::RenderFrameHost& render_frame_host,
    const content::ContextMenuParams& params,
    bool is_paste_enabled,
    bool is_paste_and_match_style_enabled);

}  // namespace fiber

#endif  // FIBER_BROWSER_HOOKS_CONTEXT_MENU_FACTORY_H_
