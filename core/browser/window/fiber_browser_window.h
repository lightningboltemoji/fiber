#ifndef FIBER_BROWSER_WINDOW_FIBER_BROWSER_WINDOW_H_
#define FIBER_BROWSER_WINDOW_FIBER_BROWSER_WINDOW_H_

#include <memory>
#include <optional>
#include <string>
#include <string_view>
#include <vector>

#include "base/functional/function_ref.h"
#include "base/memory/raw_ptr.h"
#include "base/memory/weak_ptr.h"
#include "chrome/browser/ui/browser_window.h"
#include "chrome/browser/ui/exclusive_access/exclusive_access_context.h"
#include "chrome/browser/ui/sad_tab.h"
#include "chrome/browser/ui/tabs/tab_strip_model_observer.h"
#include "components/tabs/public/tab_interface.h"
#include "content/public/browser/web_contents_observer.h"
#include "fiber/browser/dialogs/prompt_ui.h"
#include "fiber/browser/extensions/extension_window_ui.h"
#include "fiber/browser/profiles/profile_switcher_ui.h"
#include "fiber/browser/split/tab_split.h"
#include "ui/base/accelerators/accelerator.h"
#include "ui/base/window_open_disposition.h"
#include "ui/color/color_provider_source.h"
#include "ui/gfx/geometry/rect.h"
#include "ui/gfx/native_ui_types.h"

class SkBitmap;

namespace fiber {

class CardPicture;
class DownloadsWait;
class FiberStatusBubble;
class PinnedTabs;
struct PromptContent;
class WindowUI;

// Chrome's BrowserWindow for Fiber's windows, in place of Chrome's views-based
// BrowserView. It decides what the window does, and its WindowUI is the native
// window. Owned by the Browser, which deletes it via DeleteBrowserWindow() once
// closed.
class FiberBrowserWindow : public BrowserWindow,
                           public ExclusiveAccessContext,
                           public ui::AcceleratorProvider,
                           public ui::ColorProviderSource,
                           public TabStripModelObserver,
                           public content::WebContentsObserver {
 public:
  explicit FiberBrowserWindow(BrowserWindowInterface* browser);
  FiberBrowserWindow(const FiberBrowserWindow&) = delete;
  FiberBrowserWindow& operator=(const FiberBrowserWindow&) = delete;

  // The window a page is in: for a page in an extension's window, the browser
  // window its bubble is over.
  static FiberBrowserWindow* FromWebContents(
      content::WebContents* web_contents);
  static FiberBrowserWindow* FromNativeWindow(gfx::NativeWindow window);
  static FiberBrowserWindow* FromBrowser(BrowserWindowInterface* browser);

  BrowserWindowInterface* browser() const { return browser_; }
  base::WeakPtr<FiberBrowserWindow> GetWeakPtr() {
    return weak_factory_.GetWeakPtr();
  }

  WindowUI* ui() const { return ui_.get(); }
  content::WebContents* GetActiveWebContents() const;

  // Makes `web_contents` the active tab, if it's one of this window's.
  void ActivateTab(content::WebContents* web_contents);
  // See WindowUI::ShowPrompt().
  std::unique_ptr<PromptUI> ShowPrompt(const PromptContent& content,
                                       std::optional<int32_t> tab_id,
                                       PromptUI::EndedCallback ended);
  std::unique_ptr<ProfileSwitcherUI> ShowProfileSwitcher(
      const ProfileSwitcherContent& content,
      ProfileSwitcherUI::Delegate* delegate);
  std::unique_ptr<ExtensionWindowUI> AddExtensionWindow(
      ExtensionWindowUI::Delegate* delegate);

  // Called by the UI for what the user does in the window.
  void ExecuteCommand(int command, WindowOpenDisposition disposition);
  bool IsCommandEnabled(int command) const;
  bool IsActiveTabPinned() const;
  void FocusWebContents();
  // Focuses the active tab as Chrome would on switching to it.
  void RestoreFocus();
  // Selects the tab, in whichever of the profile's windows has it, and brings
  // that window forward.
  void SelectTab(int32_t tab_id);
  // Closes the active tab if it's one the user opened from another and hasn't
  // opened anything in. Returns whether it was.
  bool DropNewTab();
  // Goes back to the tab that the new one was opened from.
  void LeaveNewTab();
  // The user isn't only passing through the tab they're on.
  void DidSettleOnTab();
  // Selects the tab, for the UI to find text in its page, which it returns:
  // null if the tab is gone.
  content::WebContents* SelectTabToReveal(int32_t tab_id);
  // Closes one of this window's tabs as the user would, so its page can ask
  // first and it can be reopened (see WillCloseTabs()). A peek's lower tab
  // closes with its peek.
  void CloseTab(int32_t tab_id);
  // Makes a peek an ordinary tab (see peek/tab_peek.h).
  void ExpandPeek(int32_t tab_id);
  // Moves one of this window's tabs before another, or to the end for 0.
  void MoveTab(int32_t tab_id, int32_t before_tab_id);
  // The window's split (see split/tab_split.h).
  void SplitTab(int32_t tab_id, int32_t left_tab_id);
  // Puts a copy of a pin's or shelf page's page on the right, the pin staying
  // as it is.
  void SplitCopyOfPin(std::string_view pin_id, int32_t left_tab_id);
  void EndSplit();
  void ReverseSplit();
  // Selects the pin's tab, or opens it, putting the split's right tab beside
  // it.
  void OpenPin(std::string_view pin_id);
  void SetSplitRatio(double ratio);
  // The window's pins and their tabs; null if its profile has none.
  PinnedTabs* pinned_tabs() const { return pinned_tabs_.get(); }
  // The active tab's key passthrough (see key_passthrough.h).
  bool CanStartKeyPassthrough() const;
  void SetKeyPassthrough(bool on);
  void OnWindowActivationChanged(bool active);
  // An extension's window over this one has the keyboard, or no longer does.
  void OnExtensionWindowActivationChanged(bool active);
  void OnWindowFullscreenChanged();

  // Sends the UI what it shows of the active tab's page (the toolbar, the
  // window title, a sad tab).
  void UpdatePageState();
  // Sends the UI the active tab's docked DevTools, if any, and where they put
  // the page.
  void UpdateDevTools();
  // The button or help link of the active tab's sad tab was pressed.
  void PerformSadTabAction(SadTab::Action action);

  // BrowserWindow:
  gfx::NativeWindow GetNativeWindow() const override;
  bool IsOnCurrentWorkspace() const override;
  bool IsVisibleOnScreen() const override;
  void SetTopControlsShownRatio(content::WebContents* web_contents,
                                float ratio) override;
  bool DoBrowserControlsShrinkRendererSize(
      const content::WebContents* contents) const override;
  ui::NativeTheme* GetNativeTheme() override;
  const ui::ThemeProvider* GetThemeProvider() const override;
  int GetTopControlsHeight() const override;
  void SetTopControlsGestureScrollInProgress(bool in_progress) override;
  std::vector<StatusBubble*> GetStatusBubbles() override;
  void UpdateTitleBar() override;
  void UpdateLoadingAnimations(bool is_visible) override;
  void OnActiveTabChanged(content::WebContents* old_contents,
                          content::WebContents* new_contents,
                          int index,
                          int reason) override;
  void OnTabDetached(content::WebContents* contents, bool was_active) override;
  gfx::Size GetContentsSize() const override;
  void SetContentsSize(const gfx::Size& size) override;
  autofill::AutofillBubbleHandler* GetAutofillBubbleHandler() override;
  LocationBar* GetLocationBar() const override;
  ui::AcceleratorProvider* GetAcceleratorProvider() override;
  PinnedToolbarActions* GetPinnedToolbarActions() override;
  void SetFocusToLocationBar(bool is_user_initiated) override;
  void UpdateReloadStopState(bool is_loading, bool force) override;
  void UpdateToolbar(content::WebContents* contents) override;
  bool UpdateToolbarSecurityState() override;
  void UpdateCustomTabBarVisibility(bool visible, bool animate) override;
  void ResetToolbarTabState(content::WebContents* contents) override;
  void FocusToolbar() override;
  void ToolbarSizeChanged(bool is_animating) override;
  void TabDraggingStatusChanged(bool is_dragging) override;
  void LinkOpeningFromGesture(WindowOpenDisposition disposition) override;
  void FocusAppMenu() override;
  bool IsTabStripEditable() const override;
  void DisableTabStripEditingForTesting() override;
  bool IsToolbarVisible() const override;
  bool IsToolbarShowing() const override;
  bool IsLocationBarVisible() const override;
  void ShowUpdateChromeDialog() override;
  void ShowIntentPickerBubble(
      std::vector<apps::IntentPickerAppInfo> app_info,
      bool show_stay_in_chrome,
      bool show_remember_selection,
      apps::IntentPickerBubbleType bubble_type,
      const std::optional<url::Origin>& initiating_origin,
      IntentPickerResponse callback) override;
  void ShowBookmarkBubble(const GURL& url, bool already_bookmarked) override;
  ShowTranslateBubbleResult ShowTranslateBubble(
      content::WebContents* contents,
      translate::TranslateStep step,
      const std::string& source_language,
      const std::string& target_language,
      translate::TranslateErrors error_type,
      bool is_user_gesture) override;
  DownloadBubbleUIController* GetDownloadBubbleUIController() override;
  void ConfirmBrowserCloseWithPendingDownloads(
      int download_count,
      DownloadCloseType dialog_type,
      base::OnceCallback<void(bool)> callback) override;
  void ShowAppMenu() override;
  void PreHandleDragUpdate(const content::DropData& drop_data,
                           const gfx::PointF& point) override;
  void PreHandleDragExit() override;
  void HandleDragEnded() override;
  content::KeyboardEventProcessingResult PreHandleKeyboardEvent(
      const input::NativeWebKeyboardEvent& event) override;
  bool HandleKeyboardEvent(const input::NativeWebKeyboardEvent& event) override;
  std::unique_ptr<FindBar> CreateFindBar() override;
  web_modal::WebContentsModalDialogHost* GetWebContentsModalDialogHost()
      override;
  web_modal::WebContentsModalDialogHost* GetWebContentsModalDialogHostFor(
      content::WebContents* web_contents) override;
  void ShowAvatarBubbleFromAvatarButton(bool is_source_accelerator) override;
  void ShowHatsDialog(
      const std::string& site_id,
      const std::optional<std::string>& hats_histogram_name,
      const std::optional<uint64_t> hats_survey_ukm_id,
      base::OnceClosure success_callback,
      base::OnceClosure failure_callback,
      const SurveyBitsData& product_specific_bits_data,
      const SurveyStringData& product_specific_string_data) override;
  std::string GetWorkspace() const override;
  bool IsVisibleOnAllWorkspaces() const override;
  void ShowEmojiPanel() override;
  std::unique_ptr<content::EyeDropper> OpenEyeDropper(
      content::RenderFrameHost* frame,
      content::EyeDropperListener* listener) override;
  void ShowCaretBrowsingDialog() override;
  void CreateTabSearchBubble() override;
  void CloseTabSearchBubble() override;
  void ShowIncognitoClearBrowsingDataDialog() override;
  void ShowIncognitoHistoryDisclaimerDialog() override;
  bool IsUnframedModeEnabled() const override;
  bool GetCanResize() override;
  ui::mojom::WindowShowState GetWindowShowState() const override;
  void ShowChromeLabs() override;
  BrowserView* AsBrowserView() override;

  // ui::BaseWindow:
  void Show() override;
  void ShowInactive() override;
  void Hide() override;
  bool IsVisible() const override;
  void SetBounds(const gfx::Rect& bounds) override;
  void Close() override;
  void Activate() override;
  void Deactivate() override;
  bool IsActive() const override;
  gfx::Rect GetBounds() const override;
  bool IsMaximized() const override;
  bool IsMinimized() const override;
  bool IsFullscreen() const override;  // Also ExclusiveAccessContext.
  gfx::Rect GetRestoredBounds() const override;
  ui::mojom::WindowShowState GetRestoredState() const override;
  void Maximize() override;
  void Minimize() override;
  void Restore() override;
  void FlashFrame(bool flash) override;
  ui::ZOrderLevel GetZOrderLevel() const override;
  void SetZOrderLevel(ui::ZOrderLevel order) override;

  // ExclusiveAccessContext:
  Profile* GetProfile() override;
  void EnterFullscreen(const url::Origin& origin,
                       ExclusiveAccessBubbleType bubble_type,
                       FullscreenTabParams fullscreen_tab_params) override;
  void ExitFullscreen() override;
  void UpdateExclusiveAccessBubble(
      const ExclusiveAccessBubbleParams& params,
      ExclusiveAccessBubbleHideCallback first_hide_callback) override;
  bool IsExclusiveAccessBubbleDisplayed() const override;
  void OnExclusiveAccessUserInput() override;
  content::WebContents* GetWebContentsForExclusiveAccess() override;
  bool CanUserEnterFullscreen() const override;
  bool CanUserExitFullscreen() const override;

  // ui::AcceleratorProvider:
  bool GetAcceleratorForCommandId(int command_id,
                                  ui::Accelerator* accelerator) const override;

  // ui::ColorProviderSource (GetColorProvider() is also a BrowserWindow
  // method):
  const ui::ColorProvider* GetColorProvider() const override;
  ui::ColorProviderKey GetColorProviderKey() const override;
  ui::RendererColorMap GetRendererColorMap(
      ui::ColorProviderKey::ColorMode color_mode,
      ui::ColorProviderKey::ForcedColors forced_colors) const override;

  // TabStripModelObserver:
  void OnTabStripModelChanged(
      TabStripModel* tab_strip_model,
      const TabStripModelChange& change,
      const TabStripSelectionChange& selection) override;
  void OnTabChangedAt(tabs::TabInterface* tab,
                      TabChangeType change_type) override;
  void OnSplitTabChanged(const SplitTabChange& change) override;

  // content::WebContentsObserver (observes the active tab):
  void LoadProgressChanged(double progress) override;
  void DidStopLoading() override;
  void DidStartNavigation(
      content::NavigationHandle* navigation_handle) override;
  void BeforeUnloadFired(bool proceed) override;

 protected:
  // BrowserWindow:
  void DeleteBrowserWindow() override;

  ~FiberBrowserWindow() override;

 private:
  void UpdateLoadProgress();
  // Sends the UI the tab list, in tab strip order, the split, the peeks, and
  // the pins and shelves.
  void UpdateTabs();
  void UpdateSplit();
  void UpdatePeeks();
  void UpdatePins();
  // Runs `rearrange`, which changes the tab strip in steps, and sends the UI
  // where they end rather than each step.
  void Rearrange(base::FunctionRef<void(TabStripModel*)> rearrange);
  // The tabs the user has been to, most recent first, then the rest as they
  // were last shown. A split's right tab and peeks go with the others.
  std::vector<int32_t> GetRecentTabs() const;
  // Goes that many tabs down, or up if it's below 0.
  void StepTabs(int offset);
  // Notes where the user went from and to (see column/came_from.h), once the
  // tab strip has settled, and has the pages move accordingly.
  // Which of the pins the tab is one's, or -1. `tab` may be null.
  int PinIndexOf(tabs::TabInterface* tab) const;
  // The tab that the user opened it from, if it's an empty new tab.
  tabs::TabInterface* NewTabFrom(tabs::TabInterface* tab) const;
  void UpdateUserTab();
  // The user clicked into the page of the shown split's tab that isn't active.
  void ActivateSplitTab(int32_t tab_id);
  // Once the tab strip has changed, the split's right tab goes beside the
  // active tab, or what's left of its split (see split/tab_split.h), and the
  // peeks settle (see peek/tab_peek.h).
  void ScheduleSettle();
  void Settle();
  // Closes the tab, as the user asked. If its page shows, whether as a peek or
  // not, that goes as a snapshot.
  void CloseShownTab(tabs::TabInterface* tab);
  // The peek that shows, for an Escape that would close it: one for its page,
  // with no other keys held, and no key passthrough, which holding Escape
  // ends.
  tabs::TabInterface* PeekForEscape(
      const input::NativeWebKeyboardEvent& event) const;
  // Its page used an Escape (see fiber/renderer/page_keys.h).
  void PeekDidUseEscape(tabs::TabHandle peek);
  // What it looked like, as `peek` if it is one or else as `page`, if it's
  // known.
  void DidSnapshotTab(tabs::TabHandle tab,
                      const SkBitmap& peek,
                      scoped_refptr<CardPicture> page);
  void CloseTabNow(tabs::TabInterface* tab);
  // Session restore hides each tab it restores in the background, after the
  // UI may have put its page on screen beside the active one (a split's, a
  // peek's lower page), whose view doesn't say otherwise. Those are shown.
  void RevealPagesBeside();
  // Before the user closes `closing`. Closing the last of the window's tabs
  // that aren't pins' leaves a New Tab page in its place, and a lone New Tab
  // page stays, unless the UI confirms closing the window instead. Returns
  // whether to go ahead.
  bool WillCloseTabs(const std::vector<tabs::TabInterface*>& closing);
  // Command-T: goes to the window's blank New Tab page, if it has one, as if
  // it had just opened. Returns whether there was one.
  bool ShowBlankNewTab();
  // Opens a New Tab page if the window has no tab that isn't a pin's.
  void KeepTab();

  const raw_ptr<BrowserWindowInterface> browser_;
  // Outlives the status bubble, which refers to it.
  const std::unique_ptr<WindowUI> ui_;
  // While a close waits for downloads.
  base::WeakPtr<DownloadsWait> downloads_wait_;
  std::unique_ptr<FiberStatusBubble> status_bubble_;
  std::unique_ptr<PinnedTabs> pinned_tabs_;
  // The New Tab page opened for the last tab, while that tab's page may still
  // ask the user to stay.
  base::WeakPtr<content::WebContents> last_tab_replacement_;
  // Watches the page beside the active tab's, in its split, for focus.
  class SplitFocusObserver;
  std::unique_ptr<SplitFocusObserver> split_focus_observer_;
  // Watches a peek's page answer an Escape.
  class PeekEscapeObserver;
  std::unique_ptr<PeekEscapeObserver> peek_escape_observer_;
  bool rearranging_ = false;
  // The tab the user is on: a peek's lower tab, and a split's left.
  tabs::TabHandle user_tab_;
  // Those before it, most recent first. While the user is only passing through
  // others, it's the one they set out from.
  std::vector<tabs::TabHandle> recent_tabs_;
  // Whether the user may only be passing through that one, on the way to one
  // used earlier.
  bool passes_through_ = false;
  // Set while the user goes a tab up or down.
  bool stepping_ = false;
  // Set while the user brings back a tab they closed.
  bool reopening_ = false;
  // Set while DropNewTab() closes it.
  bool dropping_ = false;
  // Where the user's tab was in the tab strip, once it has closed.
  int closed_index_ = 0;
  // Set while the user separates the split's tabs, which ends it.
  bool ending_split_ = false;
  std::optional<EndedSplit> ended_split_;
  bool is_settle_pending_ = false;
  // The one CloseShownTab() is snapshotting.
  tabs::TabHandle closing_tab_;
  // The last split the UI was sent's, for one that ends.
  double split_ratio_ = 0.5;
  // Whether Chrome has shown the window. A startup window (see
  // ShowStartupWindow()) is on screen before then, but Chrome's startup
  // expects it hidden until it shows it.
  bool shown_ = false;
  base::WeakPtrFactory<FiberBrowserWindow> weak_factory_{this};
};

}  // namespace fiber

#endif  // FIBER_BROWSER_WINDOW_FIBER_BROWSER_WINDOW_H_
