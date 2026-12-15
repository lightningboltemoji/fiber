#include "fiber/browser/hooks/browser_window_factory.h"

#include "base/memory/raw_ref.h"
#include "chrome/browser/ui/browser_window/public/browser_window_interface.h"
#include "chrome/browser/ui/exclusive_access/exclusive_access_context.h"
#include "fiber/browser/extensions/fiber_extension_window.h"
#include "fiber/browser/window/fiber_browser_window.h"

namespace fiber {

namespace {

// Fiber's windows implement the context themselves; Chrome owns this one, and
// tears it down before the window.
class WindowExclusiveAccessContext : public ExclusiveAccessContext {
 public:
  explicit WindowExclusiveAccessContext(ExclusiveAccessContext& window)
      : window_(window) {}

  Profile* GetProfile() override { return window_->GetProfile(); }
  bool IsFullscreen() const override { return window_->IsFullscreen(); }
  void UpdateUIForTabFullscreen() override {
    window_->UpdateUIForTabFullscreen();
  }
  void EnterFullscreen(const url::Origin& origin,
                       ExclusiveAccessBubbleType bubble_type,
                       FullscreenTabParams fullscreen_tab_params) override {
    window_->EnterFullscreen(origin, bubble_type, fullscreen_tab_params);
  }
  void ExitFullscreen() override { window_->ExitFullscreen(); }
  void UpdateExclusiveAccessBubble(
      const ExclusiveAccessBubbleParams& params,
      ExclusiveAccessBubbleHideCallback first_hide_callback) override {
    window_->UpdateExclusiveAccessBubble(params,
                                         std::move(first_hide_callback));
  }
  bool IsExclusiveAccessBubbleDisplayed() const override {
    return window_->IsExclusiveAccessBubbleDisplayed();
  }
  void OnExclusiveAccessUserInput() override {
    window_->OnExclusiveAccessUserInput();
  }
  content::WebContents* GetWebContentsForExclusiveAccess() override {
    return window_->GetWebContentsForExclusiveAccess();
  }
  bool CanUserEnterFullscreen() const override {
    return window_->CanUserEnterFullscreen();
  }
  bool CanUserExitFullscreen() const override {
    return window_->CanUserExitFullscreen();
  }

 private:
  const raw_ref<ExclusiveAccessContext> window_;
};

}  // namespace

std::unique_ptr<BrowserWindow, BrowserWindowDeleter> CreateBrowserWindow(
    BrowserWindowInterface* browser) {
  switch (browser->GetType()) {
    case BrowserWindowInterface::Type::TYPE_NORMAL:
    case BrowserWindowInterface::Type::TYPE_POPUP:
      return std::unique_ptr<BrowserWindow, BrowserWindowDeleter>(
          new FiberBrowserWindow(browser));
    case BrowserWindowInterface::Type::TYPE_APP_POPUP:
      if (!FiberExtensionWindow::IsExtensionWindow(browser)) {
        return nullptr;
      }
      // A bubble over the browser window, or one of its own if there's none.
      if (FiberBrowserWindow* host = FiberExtensionWindow::HostFor(browser)) {
        return std::unique_ptr<BrowserWindow, BrowserWindowDeleter>(
            new FiberExtensionWindow(browser, host));
      }
      return std::unique_ptr<BrowserWindow, BrowserWindowDeleter>(
          new FiberBrowserWindow(browser));
    default:
      // DevTools, web app and picture-in-picture windows keep Chrome's UI.
      return nullptr;
  }
}

std::unique_ptr<ExclusiveAccessContext> CreateExclusiveAccessContext(
    BrowserWindowInterface* browser) {
  ExclusiveAccessContext* window = FiberBrowserWindow::FromBrowser(browser);
  if (!window) {
    window = FiberExtensionWindow::FromBrowser(browser);
  }
  if (!window) {
    return nullptr;
  }
  return std::make_unique<WindowExclusiveAccessContext>(*window);
}

bool IsInFiberWindow(content::WebContents* web_contents) {
  return web_contents &&
         FiberBrowserWindow::FromWebContents(web_contents) != nullptr;
}

bool IsFiberWindow(gfx::NativeWindow window) {
  return window && FiberBrowserWindow::FromNativeWindow(window) != nullptr;
}

bool IsFiberBrowser(BrowserWindowInterface* browser) {
  return FiberBrowserWindow::FromBrowser(browser) ||
         FiberExtensionWindow::FromBrowser(browser);
}

bool IsExtensionWindowBubble(BrowserWindowInterface* browser) {
  return FiberExtensionWindow::FromBrowser(browser) != nullptr;
}

}  // namespace fiber
