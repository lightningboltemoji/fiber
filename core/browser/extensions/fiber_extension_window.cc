#include "fiber/browser/extensions/fiber_extension_window.h"

#include <algorithm>
#include <utility>

#include "base/functional/bind.h"
#include "base/no_destructor.h"
#include "base/notreached.h"
#include "chrome/app/chrome_command_ids.h"
#include "chrome/browser/profiles/profile.h"
#include "chrome/browser/themes/theme_service.h"
#include "chrome/browser/ui/browser_active_state_manager/browser_active_state_manager.h"
#include "chrome/browser/ui/browser_command_controller.h"
#include "chrome/browser/ui/browser_commands.h"
#include "chrome/browser/ui/browser_init_state.h"
#include "chrome/browser/ui/browser_window/public/browser_collection.h"
#include "chrome/browser/ui/browser_window/public/browser_window_features.h"
#include "chrome/browser/ui/browser_window/public/browser_window_interface.h"
#include "chrome/browser/ui/browser_window/public/global_browser_collection.h"
#include "chrome/browser/ui/find_bar/find_bar.h"
#include "chrome/browser/ui/location_bar/location_bar.h"
#include "chrome/browser/ui/tabs/tab_strip_model.h"
#include "chrome/browser/ui/unload_controller.h"
#include "chrome/browser/ui/views/bubble_anchor_util_views.h"
#include "components/input/native_web_keyboard_event.h"
#include "components/omnibox/browser/location_bar_model.h"
#include "components/url_formatter/elide_url.h"
#include "content/public/browser/eye_dropper.h"
#include "content/public/browser/keyboard_event_processing_result.h"
#include "content/public/browser/web_contents.h"
#include "extensions/browser/unloaded_extension_reason.h"
#include "extensions/common/constants.h"
#include "extensions/common/extension.h"
#include "extensions/common/manifest_handlers/icons_handler.h"
#include "fiber/browser/extensions/extension_window_ui.h"
#include "fiber/browser/extensions/extension_windows.h"
#include "fiber/browser/window/fiber_browser_window.h"
#include "ui/base/mojom/window_show_state.mojom.h"
#include "ui/color/color_provider_manager.h"
#include "ui/native_theme/native_theme.h"

namespace fiber {

namespace {

// Rendered at up to twice this, in the bubble.
constexpr int kIconSize = 32;

std::vector<FiberExtensionWindow*>& AllWindows() {
  static base::NoDestructor<std::vector<FiberExtensionWindow*>> windows;
  return *windows;
}

// Commands that act on the window's page, which run on its browser while the
// page has focus. The rest (a new tab, the command palette…) are the browser
// window's.
bool IsPageCommand(int command) {
  switch (command) {
    case IDC_BACK:
    case IDC_FORWARD:
    case IDC_RELOAD:
    case IDC_RELOAD_BYPASSING_CACHE:
    case IDC_RELOAD_CLEARING_CACHE:
    case IDC_STOP:
    case IDC_CLOSE_TAB:
    case IDC_CLOSE_WINDOW:
    case IDC_ZOOM_PLUS:
    case IDC_ZOOM_NORMAL:
    case IDC_ZOOM_MINUS:
    case IDC_DEV_TOOLS:
    case IDC_DEV_TOOLS_CONSOLE:
    case IDC_DEV_TOOLS_INSPECT:
    case IDC_DEV_TOOLS_TOGGLE:
      return true;
    default:
      return false;
  }
}

}  // namespace

// Chrome expects every window to have one. The panel shows the page's site
// instead, when it isn't the extension's.
class ExtensionWindowLocationBar : public LocationBar {
 public:
  explicit ExtensionWindowLocationBar(BrowserWindowInterface* browser)
      : LocationBar(chrome::BrowserCommandController::From(browser)),
        browser_(browser) {}

  // LocationBar:
  void FocusLocation(bool is_user_initiated,
                     bool clear_focus_if_failed) override {}
  void FocusSearch() override {}
  void UpdateFocusBehavior(bool toolbar_visible) override {}
  void UpdateContentSettingsIcons() override {}
  void SaveStateToContents(content::WebContents* contents) override {}
  void Revert() override {}
  OmniboxView* GetOmniboxView() override { return nullptr; }
  OmniboxPopupView* GetOmniboxPopupView() override { return nullptr; }
  OmniboxController* GetOmniboxController() override { return nullptr; }
  bool ShouldCloseOmniboxPopup(ui::MouseEvent* event) override { return false; }
  content::WebContents* GetWebContents() override {
    return browser_->GetTabStripModel()->GetActiveWebContents();
  }
  LocationBarModel* GetLocationBarModel() override {
    return LocationBarModel::From(browser_.get());
  }
  std::optional<bubble_anchor_util::AnchorConfiguration> GetChipAnchor()
      override {
    return std::nullopt;
  }
  ChipController* GetChipController() override { return nullptr; }
  void AnnounceAlert(const std::u16string& announcement) override {}
  bool CanAnnounceAlert() const override { return false; }
  bool ShouldFallbackToWindowContentsAnchor() const override { return false; }
  void OnChanged() override {}
  void UpdateWithoutTabRestore() override {}
  ui::TrackedElement* GetAnchorOrNull() override { return nullptr; }
  BrowserWindowInterface* GetBrowser() override { return browser_; }
  Profile* GetProfile() override { return browser_->GetProfile(); }
  bool IsInitialized() const override { return true; }
  bool IsVisible() const override { return false; }
  bool IsDrawn() const override { return false; }
  bool IsFullscreen() const override { return false; }
  bool IsEditingOrEmpty() const override { return false; }
  bool IsMouseHovered() const override { return false; }
  bool IsFocusWithin() const override { return false; }
  void InvalidateLayout() override {}
  gfx::Rect Bounds() const override { return gfx::Rect(); }
  gfx::Rect BoundsInScreen() const override { return gfx::Rect(); }
  gfx::Size MinimumSize() const override { return gfx::Size(); }
  gfx::Size PreferredSize() const override { return gfx::Size(); }
  void Update(content::WebContents* contents) override {}
  void ResetTabState(content::WebContents* contents) override {}
  bool HasSecurityStateChanged() override { return false; }
  LocationBarTesting* GetLocationBarForTesting() override { return nullptr; }

 private:
  const raw_ptr<BrowserWindowInterface> browser_;
};

std::unique_ptr<BrowserWindow, BrowserWindowDeleter> CreateExtensionBubble(
    BrowserWindowInterface* browser) {
  // Over the profile's last active window.
  FiberBrowserWindow* host = nullptr;
  GlobalBrowserCollection::GetInstance()->ForEach(
      [&](BrowserWindowInterface* other) {
        if (other->GetProfile() == browser->GetProfile() &&
            !other->IsDeleteScheduled()) {
          host = FiberBrowserWindow::FromBrowser(other);
        }
        return !host;
      },
      BrowserCollection::Order::kActivation);
  return std::unique_ptr<BrowserWindow, BrowserWindowDeleter>(
      host ? new FiberExtensionWindow(browser, host) : nullptr);
}

ExclusiveAccessContext* ExtensionBubbleContext(
    BrowserWindowInterface* browser) {
  return FiberExtensionWindow::FromBrowser(browser);
}

FiberBrowserWindow* HostOfExtensionWindow(BrowserWindowInterface* browser) {
  FiberExtensionWindow* window = FiberExtensionWindow::FromBrowser(browser);
  return window ? window->host() : nullptr;
}

// static
FiberExtensionWindow* FiberExtensionWindow::GetActiveOver(
    const FiberBrowserWindow* host) {
  auto window =
      std::ranges::find_if(AllWindows(), [host](FiberExtensionWindow* window) {
        return window->active_ && window->host() == host;
      });
  return window != AllWindows().end() ? *window : nullptr;
}

// static
FiberExtensionWindow* FiberExtensionWindow::FromBrowser(
    BrowserWindowInterface* browser) {
  BrowserWindow* window =
      browser ? BrowserWindow::FromBrowser(browser) : nullptr;
  for (FiberExtensionWindow* extension_window : AllWindows()) {
    if (extension_window == window) {
      return extension_window;
    }
  }
  return nullptr;
}

FiberExtensionWindow::FiberExtensionWindow(BrowserWindowInterface* browser,
                                           FiberBrowserWindow* host)
    : browser_(browser),
      extension_id_(ExtensionOfWindow(browser)->id()),
      host_(host->GetWeakPtr()),
      location_bar_(std::make_unique<ExtensionWindowLocationBar>(browser)) {
  AllWindows().push_back(this);
  ui_ = host->AddExtensionWindow(this);
  const extensions::Extension* extension = ExtensionOfWindow(browser_);
  ui_->SetTitle(extension->name());
  icon_ = std::make_unique<extensions::IconImage>(
      browser_->GetProfile(), extension,
      extensions::IconsInfo::GetIcons(extension), kIconSize, gfx::ImageSkia(),
      this);
  // It loads once asked for, and then tells this.
  icon_->image_skia().EnsureRepsForSupportedScales();
  const gfx::Size frame_size =
      BrowserInitState::From(browser_)->create_params().initial_bounds.size();
  SetContentsSize(gfx::Size(
      frame_size.width(),
      std::max(frame_size.height() - ExtensionWindowUI::TitleBarHeight(), 0)));
  host_did_close_subscription_ =
      host->browser()->RegisterBrowserDidClose(base::BindRepeating(
          &FiberExtensionWindow::OnHostDidClose, base::Unretained(this)));
  registry_observation_.Observe(
      extensions::ExtensionRegistry::Get(browser_->GetProfile()));
}

FiberExtensionWindow::~FiberExtensionWindow() {
  std::erase(AllWindows(), this);
  browser_->GetFeatures().TearDownPreBrowserWindowDestruction();
  Observe(nullptr);
}

void FiberExtensionWindow::DeleteBrowserWindow() {
  delete this;
}

void FiberExtensionWindow::OnCloseRequested() {
  Close();
}

void FiberExtensionWindow::OnExpanded() {
  FocusPage();
}

void FiberExtensionWindow::OnActivationChanged(bool active) {
  active_ = active;
  // As FiberBrowserWindow::OnWindowActivationChanged().
  if (active && browser_->IsDeleteScheduled()) {
    return;
  }
  if (active) {
    BrowserActiveStateManager::From(browser_)->DidBecomeActive();
  } else {
    BrowserActiveStateManager::From(browser_)->DidBecomeInactive();
  }
  if (host_) {
    // One of them is active at a time, as far as Chrome and extensions know.
    host_->OnExtensionWindowActivationChanged(active);
  }
}

void FiberExtensionWindow::ExecuteCommand(int command,
                                          WindowOpenDisposition disposition) {
  if (!IsPageCommand(command)) {
    if (host_) {
      host_->ExecuteCommand(command, disposition);
    }
    return;
  }
  if (chrome::IsCommandEnabled(browser_, command)) {
    chrome::ExecuteCommandWithDisposition(browser_, command, disposition);
  }
}

bool FiberExtensionWindow::IsCommandEnabled(int command) const {
  if (!IsPageCommand(command)) {
    return host_ && host_->IsCommandEnabled(command);
  }
  return chrome::IsCommandEnabled(browser_, command);
}

content::WebContents* FiberExtensionWindow::GetActiveWebContents() const {
  return browser_->GetTabStripModel()->GetActiveWebContents();
}

void FiberExtensionWindow::OnHostDidClose(BrowserWindowInterface* host) {
  Close();
}

bool FiberExtensionWindow::ShowsOwnPage() const {
  content::WebContents* contents = GetActiveWebContents();
  const GURL url = contents ? contents->GetLastCommittedURL() : GURL();
  return url.SchemeIs(extensions::kExtensionScheme) &&
         url.host() == extension_id_;
}

void FiberExtensionWindow::UpdateSite() {
  content::WebContents* contents = GetActiveWebContents();
  const GURL url = contents ? contents->GetLastCommittedURL() : GURL();
  ui_->SetSite(
      url.is_empty() || ShowsOwnPage()
          ? std::u16string()
          : url_formatter::FormatUrlForSecurityDisplay(
                url, url_formatter::SchemeDisplay::OMIT_HTTP_AND_HTTPS));
}

void FiberExtensionWindow::FocusPage() {
  if (content::WebContents* contents = GetActiveWebContents()) {
    contents->Focus();
  }
}

// BrowserWindow:

gfx::NativeWindow FiberExtensionWindow::GetNativeWindow() const {
  // The browser window's, which dialogs for the page go over.
  return host_ ? host_->GetNativeWindow() : gfx::NativeWindow();
}

bool FiberExtensionWindow::IsOnCurrentWorkspace() const {
  return host_ && host_->IsOnCurrentWorkspace();
}

bool FiberExtensionWindow::IsVisibleOnScreen() const {
  return !IsMinimized() && host_ && host_->IsVisibleOnScreen();
}

void FiberExtensionWindow::SetTopControlsShownRatio(
    content::WebContents* web_contents,
    float ratio) {}

bool FiberExtensionWindow::DoBrowserControlsShrinkRendererSize(
    const content::WebContents* contents) const {
  return false;
}

ui::NativeTheme* FiberExtensionWindow::GetNativeTheme() {
  return ui::NativeTheme::GetInstanceForNativeUi();
}

const ui::ThemeProvider* FiberExtensionWindow::GetThemeProvider() const {
  return &ThemeService::GetThemeProviderForProfile(browser_->GetProfile());
}

const ui::ColorProvider* FiberExtensionWindow::GetColorProvider() const {
  return ui::ColorProviderManager::Get().GetColorProviderFor(
      ui::NativeTheme::GetInstanceForNativeUi()->GetColorProviderKey(
          /*custom_theme=*/nullptr));
}

int FiberExtensionWindow::GetTopControlsHeight() const {
  return 0;
}

void FiberExtensionWindow::SetTopControlsGestureScrollInProgress(
    bool in_progress) {}

std::vector<StatusBubble*> FiberExtensionWindow::GetStatusBubbles() {
  return {};
}

void FiberExtensionWindow::UpdateTitleBar() {}

void FiberExtensionWindow::UpdateLoadingAnimations(bool is_visible) {}

void FiberExtensionWindow::OnActiveTabChanged(
    content::WebContents* old_contents,
    content::WebContents* new_contents,
    int index,
    int reason) {
  ui_->SetPage(new_contents);
  if (host_) {
    new_contents->SetColorProviderSource(host_.get());
  }
  Observe(new_contents);
  UpdateSite();
}

void FiberExtensionWindow::OnTabDetached(content::WebContents* contents,
                                         bool was_active) {
  if (was_active) {
    ui_->SetPage(nullptr);
    Observe(nullptr);
  }
}

gfx::Size FiberExtensionWindow::GetContentsSize() const {
  return contents_size_;
}

void FiberExtensionWindow::SetContentsSize(const gfx::Size& size) {
  contents_size_ = size;
  ui_->SetContentsSize(size);
}

autofill::AutofillBubbleHandler*
FiberExtensionWindow::GetAutofillBubbleHandler() {
  return nullptr;
}

LocationBar* FiberExtensionWindow::GetLocationBar() const {
  return location_bar_.get();
}

ui::AcceleratorProvider* FiberExtensionWindow::GetAcceleratorProvider() {
  return this;
}

PinnedToolbarActions* FiberExtensionWindow::GetPinnedToolbarActions() {
  return nullptr;
}

void FiberExtensionWindow::SetFocusToLocationBar(bool is_user_initiated) {}

void FiberExtensionWindow::UpdateReloadStopState(bool is_loading, bool force) {}

void FiberExtensionWindow::UpdateToolbar(content::WebContents* contents) {}

bool FiberExtensionWindow::UpdateToolbarSecurityState() {
  return false;
}

void FiberExtensionWindow::UpdateCustomTabBarVisibility(bool visible,
                                                        bool animate) {}

void FiberExtensionWindow::ResetToolbarTabState(
    content::WebContents* contents) {}

void FiberExtensionWindow::FocusToolbar() {}

void FiberExtensionWindow::ToolbarSizeChanged(bool is_animating) {}

void FiberExtensionWindow::TabDraggingStatusChanged(bool is_dragging) {}

void FiberExtensionWindow::LinkOpeningFromGesture(
    WindowOpenDisposition disposition) {}

void FiberExtensionWindow::FocusAppMenu() {}

bool FiberExtensionWindow::IsTabStripEditable() const {
  // False means a tab drag is in progress, which fails the tabs and windows
  // APIs for every window in the profile, this one's windows.remove() included.
  return true;
}

void FiberExtensionWindow::DisableTabStripEditingForTesting() {}

bool FiberExtensionWindow::IsToolbarVisible() const {
  return false;
}

bool FiberExtensionWindow::IsToolbarShowing() const {
  return false;
}

bool FiberExtensionWindow::IsLocationBarVisible() const {
  return false;
}

void FiberExtensionWindow::ShowUpdateChromeDialog() {}

void FiberExtensionWindow::ShowIntentPickerBubble(
    std::vector<apps::IntentPickerAppInfo> app_info,
    bool show_stay_in_chrome,
    bool show_remember_selection,
    apps::IntentPickerBubbleType bubble_type,
    const std::optional<url::Origin>& initiating_origin,
    IntentPickerResponse callback) {}

void FiberExtensionWindow::ShowBookmarkBubble(const GURL& url,
                                              bool already_bookmarked) {}

ShowTranslateBubbleResult FiberExtensionWindow::ShowTranslateBubble(
    content::WebContents* contents,
    translate::TranslateStep step,
    const std::string& source_language,
    const std::string& target_language,
    translate::TranslateErrors error_type,
    bool is_user_gesture) {
  return ShowTranslateBubbleResult::kBrowserWindowNotValid;
}

DownloadBubbleUIController*
FiberExtensionWindow::GetDownloadBubbleUIController() {
  return nullptr;
}

void FiberExtensionWindow::ConfirmBrowserCloseWithPendingDownloads(
    int download_count,
    DownloadCloseType dialog_type,
    base::OnceCallback<void(bool)> callback) {
  // Its profile's downloads wait on the browser window's close, not this.
  std::move(callback).Run(true);
}

void FiberExtensionWindow::ShowAppMenu() {}

void FiberExtensionWindow::PreHandleDragUpdate(
    const content::DropData& drop_data,
    const gfx::PointF& point) {}

void FiberExtensionWindow::PreHandleDragExit() {}

void FiberExtensionWindow::HandleDragEnded() {}

content::KeyboardEventProcessingResult
FiberExtensionWindow::PreHandleKeyboardEvent(
    const input::NativeWebKeyboardEvent& event) {
  return content::KeyboardEventProcessingResult::NOT_HANDLED;
}

bool FiberExtensionWindow::HandleKeyboardEvent(
    const input::NativeWebKeyboardEvent& event) {
  if (event.skip_if_unhandled ||
      event.GetType() == input::NativeWebKeyboardEvent::Type::kChar) {
    return false;
  }
  return ui_->HandleKeyboardEvent(event);
}

std::unique_ptr<FindBar> FiberExtensionWindow::CreateFindBar() {
  // Unreachable: find is off for extension windows (hooks/commands.cc).
  NOTREACHED();
}

web_modal::WebContentsModalDialogHost*
FiberExtensionWindow::GetWebContentsModalDialogHost() {
  return nullptr;
}

web_modal::WebContentsModalDialogHost*
FiberExtensionWindow::GetWebContentsModalDialogHostFor(
    content::WebContents* web_contents) {
  return nullptr;
}

void FiberExtensionWindow::ShowAvatarBubbleFromAvatarButton(
    bool is_source_accelerator) {}

void FiberExtensionWindow::ShowHatsDialog(
    const std::string& site_id,
    const std::optional<std::string>& hats_histogram_name,
    const std::optional<uint64_t> hats_survey_ukm_id,
    base::OnceClosure success_callback,
    base::OnceClosure failure_callback,
    const SurveyBitsData& product_specific_bits_data,
    const SurveyStringData& product_specific_string_data) {
  std::move(failure_callback).Run();
}

std::string FiberExtensionWindow::GetWorkspace() const {
  return std::string();
}

bool FiberExtensionWindow::IsVisibleOnAllWorkspaces() const {
  return false;
}

void FiberExtensionWindow::ShowEmojiPanel() {
  ui_->ShowEmojiPanel();
}

std::unique_ptr<content::EyeDropper> FiberExtensionWindow::OpenEyeDropper(
    content::RenderFrameHost* frame,
    content::EyeDropperListener* listener) {
  return nullptr;
}

void FiberExtensionWindow::ShowCaretBrowsingDialog() {}

void FiberExtensionWindow::CreateTabSearchBubble() {}

void FiberExtensionWindow::CloseTabSearchBubble() {}

void FiberExtensionWindow::ShowIncognitoClearBrowsingDataDialog() {}

void FiberExtensionWindow::ShowIncognitoHistoryDisclaimerDialog() {}

bool FiberExtensionWindow::IsUnframedModeEnabled() const {
  return false;
}

bool FiberExtensionWindow::GetCanResize() {
  return true;
}

ui::mojom::WindowShowState FiberExtensionWindow::GetWindowShowState() const {
  return IsMinimized() ? ui::mojom::WindowShowState::kMinimized
                       : ui::mojom::WindowShowState::kDefault;
}

void FiberExtensionWindow::ShowChromeLabs() {}

BrowserView* FiberExtensionWindow::AsBrowserView() {
  return nullptr;
}

// ui::BaseWindow:

void FiberExtensionWindow::Show() {
  // Like FiberBrowserWindow::Show(): the browser counts as the last active one
  // as soon as this returns.
  BrowserActiveStateManager::From(browser_)->DidBecomeActive();
  Activate();
}

void FiberExtensionWindow::ShowInactive() {
  shown_ = true;
  ui_->Collapse();
}

void FiberExtensionWindow::Hide() {
  ui_->Collapse();
}

bool FiberExtensionWindow::IsVisible() const {
  return shown_;
}

void FiberExtensionWindow::SetBounds(const gfx::Rect& bounds) {
  // Only the size: the bubble stays where the user put it.
  SetContentsSize(gfx::Size(
      bounds.width(),
      std::max(bounds.height() - ExtensionWindowUI::TitleBarHeight(), 0)));
}

void FiberExtensionWindow::Close() {
  // As FiberBrowserWindow::Close(): unload handlers may stop the close, and
  // otherwise the Browser calls this again once its tab is gone.
  UnloadController* unload_controller = UnloadController::From(browser_);
  if (!unload_controller->HandleBeforeClose()) {
    return;
  }
  unload_controller->OnWindowClosing();
  shown_ = false;
  ui_->Close();
}

void FiberExtensionWindow::Activate() {
  shown_ = true;
  ui_->Expand();
  if (host_) {
    host_->Activate();
  }
  FocusPage();
}

void FiberExtensionWindow::Deactivate() {}

bool FiberExtensionWindow::IsActive() const {
  return active_;
}

gfx::Rect FiberExtensionWindow::GetBounds() const {
  gfx::Rect bounds = ui_->GetPageBounds();
  const int title_bar = ExtensionWindowUI::TitleBarHeight();
  bounds.Outset(gfx::Outsets::TLBR(title_bar, 0, 0, 0));
  return bounds;
}

bool FiberExtensionWindow::IsMaximized() const {
  return false;
}

bool FiberExtensionWindow::IsMinimized() const {
  return shown_ && !ui_->IsExpanded();
}

bool FiberExtensionWindow::IsFullscreen() const {
  return false;
}

gfx::Rect FiberExtensionWindow::GetRestoredBounds() const {
  return GetBounds();
}

ui::mojom::WindowShowState FiberExtensionWindow::GetRestoredState() const {
  return ui::mojom::WindowShowState::kDefault;
}

void FiberExtensionWindow::Maximize() {}

void FiberExtensionWindow::Minimize() {
  ui_->Collapse();
}

void FiberExtensionWindow::Restore() {
  ui_->Expand();
}

void FiberExtensionWindow::FlashFrame(bool flash) {}

ui::ZOrderLevel FiberExtensionWindow::GetZOrderLevel() const {
  return ui::ZOrderLevel::kNormal;
}

void FiberExtensionWindow::SetZOrderLevel(ui::ZOrderLevel order) {}

// ExclusiveAccessContext:

Profile* FiberExtensionWindow::GetProfile() {
  return browser_->GetProfile();
}

void FiberExtensionWindow::EnterFullscreen(
    const url::Origin& origin,
    ExclusiveAccessBubbleType bubble_type,
    FullscreenTabParams fullscreen_tab_params) {}

void FiberExtensionWindow::ExitFullscreen() {}

void FiberExtensionWindow::UpdateExclusiveAccessBubble(
    const ExclusiveAccessBubbleParams& params,
    ExclusiveAccessBubbleHideCallback first_hide_callback) {}

bool FiberExtensionWindow::IsExclusiveAccessBubbleDisplayed() const {
  return false;
}

void FiberExtensionWindow::OnExclusiveAccessUserInput() {}

content::WebContents* FiberExtensionWindow::GetWebContentsForExclusiveAccess() {
  // None: a page in a bubble can't go fullscreen or lock the pointer, and
  // Chrome turns it down rather than leave it waiting.
  return nullptr;
}

bool FiberExtensionWindow::CanUserEnterFullscreen() const {
  return false;
}

bool FiberExtensionWindow::CanUserExitFullscreen() const {
  return true;
}

// ui::AcceleratorProvider:

bool FiberExtensionWindow::GetAcceleratorForCommandId(
    int command_id,
    ui::Accelerator* accelerator) const {
  return ui_->GetAcceleratorForCommandId(command_id, accelerator);
}

// extensions::IconImage::Observer:

void FiberExtensionWindow::OnExtensionIconImageChanged(
    extensions::IconImage* image) {
  ui_->SetIcon(image->image_skia());
}

void FiberExtensionWindow::OnExtensionUnloaded(
    content::BrowserContext* browser_context,
    const extensions::Extension* extension,
    extensions::UnloadedExtensionReason reason) {
  // Chrome closes the extension's own pages, but gives a window whose last tab
  // was one a New Tab page. It leaves those of one that crashed.
  if (extension->id() == extension_id_ && ShowsOwnPage() &&
      reason != extensions::UnloadedExtensionReason::TERMINATE) {
    Close();
  }
}

// content::WebContentsObserver:

void FiberExtensionWindow::PrimaryPageChanged(content::Page& page) {
  UpdateSite();
}

}  // namespace fiber
