#ifndef FIBER_BROWSER_WINDOW_WINDOW_UI_H_
#define FIBER_BROWSER_WINDOW_WINDOW_UI_H_

#include <cstdint>
#include <memory>
#include <optional>
#include <set>
#include <string>
#include <utility>
#include <vector>

#include "base/containers/span.h"
#include "base/memory/raw_ptr.h"
#include "base/memory/scoped_refptr.h"
#include "base/memory/weak_ptr.h"
#include "base/timer/timer.h"
#include "chrome/browser/devtools/devtools_contents_resizing_strategy.h"
#include "components/tabs/public/tab_interface.h"
#include "fiber/browser/dialogs/prompt_ui.h"
#include "fiber/browser/extensions/extension_window_ui.h"
#include "fiber/browser/overlay/ui_overlay.h"
#include "fiber/browser/profiles/profile_switcher_ui.h"
#include "fiber/browser/window/pages_view.h"
#include "third_party/skia/include/core/SkBitmap.h"
#include "ui/base/base_window.h"
#include "ui/gfx/geometry/rect.h"
#include "ui/gfx/geometry/size.h"

class FindBar;
class LocationBar;
class SadTab;
class TabStripModel;

namespace content {
enum class KeyboardEventProcessingResult;
class WebContents;
}  // namespace content

namespace input {
struct NativeWebKeyboardEvent;
}

namespace tabs {
class TabInterface;
}

namespace ui {
class Accelerator;
}

namespace fiber {

struct ColumnMove;
class CardPicture;
class CardPictures;
class FiberBrowserWindow;
class FiberDownloads;
class FiberExtensionsToolbar;
class FiberLocationBar;
class HistorySwipeNavigation;
class OmniboxUI;
class TabIndexSource;
struct PinState;
struct PromptContent;
struct ShelfState;

// What the window shows of the active tab's page, besides the page.
struct PageState {
  std::u16string title;
  bool can_go_back = false;
  bool can_go_forward = false;
  bool loading = false;
  bool new_tab_page = false;
  // Null unless the page's renderer is gone.
  raw_ptr<SadTab> sad_tab = nullptr;
  bool key_passthrough = false;
};

// The window's split (see split/tab_split.h).
struct SplitState {
  raw_ptr<tabs::TabInterface> left;
  raw_ptr<tabs::TabInterface> right;
  double ratio;
  // The page beside the active tab's; null if the active tab isn't in it.
  raw_ptr<content::WebContents> other;
  bool other_is_new_tab_page;
};

// A peek and the tab it's over (see peek/tab_peek.h).
struct PeekState {
  raw_ptr<tabs::TabInterface> lower;
  raw_ptr<tabs::TabInterface> peek;
  // Whether one of them is the active tab.
  bool is_shown;
};

// A FiberBrowserWindow's native window and the UI in it. It shows what it's
// told and asks the window for the rest. The window's UI and what it does are
// here, and the platform's native window is its subclass's.
class WindowUI : public ui::BaseWindow,
                 public UiOverlay::Delegate,
                 public PagesView::Delegate {
 public:
  static std::unique_ptr<WindowUI> Create(FiberBrowserWindow* window);

  WindowUI(const WindowUI&) = delete;
  WindowUI& operator=(const WindowUI&) = delete;
  ~WindowUI() override;

  UiOverlay* overlay() const { return overlay_.get(); }

  // Makes the native window, which may call `window` before this returns.
  void Open();
  // Lets go of what uses the browser's features, which go next.
  void ReleaseBrowser();
  // For good: the window has already asked its pages.
  void Close() final;

  // Null until Open() returns.
  LocationBar* GetLocationBar() const;
  std::unique_ptr<FindBar> CreateFindBar();

  // The native window, beyond ui::BaseWindow. Show() gives the active tab the
  // focus.
  virtual void SetFullscreen(bool fullscreen) = 0;
  virtual gfx::Size GetContentsSize() const = 0;
  virtual void SetContentsSize(const gfx::Size& size) = 0;
  virtual bool IsOnCurrentWorkspace() const = 0;
  virtual bool IsVisibleOnAllWorkspaces() const = 0;
  // Whether any of it can be seen, with other windows over it.
  virtual bool IsVisibleOnScreen() const = 0;
  virtual void ShowEmojiPanel() {}

  // The active tab's page, or null for none.
  void SetContents(content::WebContents* contents);
  // The active tab's docked DevTools, or null, and where they put the page.
  void SetDevTools(content::WebContents* devtools,
                   const DevToolsContentsResizingStrategy& strategy);
  void SetPageState(const PageState& state);
  // For a popup, once its address may have changed, or how secure it is.
  void UpdateAddressBar();
  void SetLoading(bool loading, double progress);
  void SetTabs(const TabStripModel& model);
  void SetSplit(const std::optional<SplitState>& split);
  void SetPeeks(const std::vector<PeekState>& peeks);
  void SetPins(const std::vector<PinState>& pins,
               const std::vector<ShelfState>& shelves);
  // A page opened `tab` from `opener`, in front or behind.
  void DidOpenTab(tabs::TabInterface* tab, tabs::TabInterface* opener);
  // The active tab's page is about to change.
  void WillNavigate(content::WebContents* contents);
  // It has, or it stays as it is after all.
  void DidNavigate();
  // The user is in this window, and was in another.
  void DidActivate();
  // The user has gone to the active tab's page from another tab's. If it's an
  // empty new tab, `from` is the tab that it goes back to, or else 0.
  void DidGoToPage(const ColumnMove& move, int32_t from);
  // The tab with that page is loading, say, or has loaded.
  void DidChangeTab(content::WebContents* contents);
  // What the active tab's page looks like, as it's about to close.
  void WillClosePage(content::WebContents* contents,
                     scoped_refptr<CardPicture> picture);
  // Whether the pages move as the user goes from one to another.
  bool MovesPages() const;
  // Tells the UI once the page has drawn in the window.
  void TellWhenDrawn(content::WebContents* contents);
  // Has the UI forget the page, which is leaving the window.
  void ForgetPage(content::WebContents* contents);
  // Has the fingers that are on the touchpad swipe between the pages of
  // `contents`, and goes to the one they land on. Returns false if it isn't the
  // window's page, or the last swipe isn't over.
  bool BeginHistorySwipe(content::WebContents* contents, bool back);

  // The peek that shows is about to close. `snapshot` is of its page, empty if
  // there's none.
  void WillClosePeek(int32_t tab_id, const SkBitmap& snapshot);
  // Whether an Escape closes the peek without asking its page, as the user has
  // been told that another does.
  bool ConfirmClosePeek();
  void PeekDidUseEscape();

  // Returns whether to close the window with its last tab, or asks and returns
  // false.
  bool ConfirmCloseWindow();

  // Over tab `tab_id`'s page while it's active, or without one, over whichever
  // is and brought forward, ahead of the tabs' own. It takes the place of any
  // other of the tab's or window's, and the keyboard, unless the UI has that.
  std::unique_ptr<PromptUI> ShowPrompt(const PromptContent& content,
                                       std::optional<int32_t> tab_id,
                                       PromptUI::EndedCallback ended);

  // Brings the window forward, with the switcher over it in place of any other.
  // `delegate` outlives what it returns.
  std::unique_ptr<ProfileSwitcherUI> ShowProfileSwitcher(
      const ProfileSwitcherContent& content,
      ProfileSwitcherUI::Delegate* delegate);

  // `delegate` outlives what it returns.
  std::unique_ptr<ExtensionWindowUI> AddExtensionWindow(
      ExtensionWindowUI::Delegate* delegate);

  void SetStatusText(const std::u16string& text);
  void HideStatusText();
  // Hidden while a page is fullscreen.
  void SetControlsVisible(bool visible);
  void ShowCommandPalette();
  // Goes to the tab `by` further on in `recent`, whose first is the one the
  // user is on, or shows them all to go on through while Control is held.
  void SwitchThroughRecent(const std::vector<int32_t>& recent, int by);

  // Whether the active tab's page has the keyboard, not its DevTools or the UI.
  bool IsActivePageFocused() const;
  // Whether what's happening now is the user pressing a mouse button.
  bool IsHandlingClick() const;
  // As in content::WebContentsDelegate, for the window's shortcuts.
  virtual content::KeyboardEventProcessingResult PreHandleKeyboardEvent(
      const input::NativeWebKeyboardEvent& event) = 0;
  virtual bool HandleKeyboardEvent(
      const input::NativeWebKeyboardEvent& event) = 0;
  // For a page in an extension's window over this one, which has first say in
  // what a shortcut does.
  virtual bool HandleKeyboardEventIn(
      ExtensionWindowUI::Delegate& extension_window,
      const input::NativeWebKeyboardEvent& event) = 0;
  virtual bool GetAcceleratorForCommandId(
      int command_id,
      ui::Accelerator* accelerator) const = 0;

  // UiOverlay::Delegate:
  void FocusPage() final;
  void RestoreFocus() final;
  bool DropNewTab() final;
  void DidShowTabs() override;
  void DidHideTabs() override;
  void PlacePeek(const FiberUiPanel* card, float cover) final;
  void PlaceSwipe(float x) final;
  void PlaceColumn(const FiberUiPanel* front, const FiberUiPanel* left) final;
  void PlaceBack(const FiberUiPanel* active,
                 const FiberUiPanel* shown,
                 const FiberUiPanel* split) final;
  void ShowCards(base::span<const FiberUiCard> cards) final;
  void SetNearTabs(base::span<const int32_t> tabs,
                   base::span<const int32_t> in_sight) final;
  void ShowPageOf(int32_t tab) final;
  void SetBackdropOf(int32_t tab) final;
  void HandleTabEvent(const FiberUiEvent& event) final;

  // PagesView::Delegate:
  void OnPagesPlaced() final;
  void OnSplitDragged(double ratio) final;

 protected:
  explicit WindowUI(FiberBrowserWindow* window);

  // Makes the native window, with the view for its pages in it.
  virtual void OpenWindow() = 0;
  virtual void CloseWindow() = 0;
  virtual PagesView& GetPages() const = 0;
  virtual void UpdateTitle() = 0;
  // Of a popup's (see address_bar.h), and where in it the address starts.
  virtual int GetAddressBarHeight() const = 0;
  virtual int GetAddressBarStart() const = 0;
  virtual void OnControlsVisibleChanged() {}
  // Keeps the window big enough for DevTools beside a page as big as its least
  // size, growing it if it isn't. Empty without any.
  virtual void SetRoomForDevTools(const gfx::Size& devtools) {}
  // The UI goes before the native window does, so its subclass's destructor
  // calls this.
  void DestroyUi();

  FiberBrowserWindow* window() const { return window_; }
  bool shows_controls() const { return shows_controls_; }
  // 0 for a window without one.
  int address_bar_height() const;

 private:
  // Those of FIBER_UI_NEW_TAB_COMMAND on that can run, as bits.
  int GetPaletteCommands() const;
  void RunPaletteCommand(int command);
  // Tells the UI where the peek is, and how it came to be.
  void SendPeek(int how);
  // Puts the pages where the active tab, its split and its peek have them.
  void PlacePages();
  // Not while a page is in full screen, which is by itself.
  bool ShowsSplit() const { return split_ && shows_controls_; }
  bool ShowsPeek() const { return peek_ && shows_controls_; }
  void SendSplit();
  void FinishHistorySwipe(bool landed);
  // Gets what a swipe could go to next ready.
  void ReadyHistorySwipe();
  void SetSwipePages();
  // The one window that has them, as they're tens of megabytes each: the one
  // used last. Then it's `next`, if there is one.
  static WindowUI* WindowWithSwipePages(WindowUI* next = nullptr);
  // Those that the window shows for the active tab.
  std::vector<PagesView::Page> GetShownPages() const;
  // Of those, the one that the active tab's card is of: a split's left, though
  // its right may be the one that's active.
  content::WebContents* GetCardContents() const;
  // Takes a picture of the page, for its card, and keeps it in the window until
  // then. For a peek's or its lower tab's, that's both, as their card has both.
  void TakePicture(content::WebContents* contents);
  void TakePictureOfOnly(content::WebContents* contents);
  void DidTakePicture(base::WeakPtr<content::WebContents> page, int32_t tab);
  // Takes new ones of the pages whose cards are in sight, if they were another
  // size as theirs were taken, and so are to be laid out differently.
  void FreshenPictures();
  // Once the page behind the cards has another picture.
  void RenewBackdrop(int32_t tab_id);
  void PutOutOfSight(content::WebContents* contents);
  // Puts the page where it is in `from` as all of that goes to `to`.
  void PlaceAsPartOf(const gfx::Rect& from,
                     const FiberUiPanel& to,
                     content::WebContents* contents);
  // The peek and its lower tab that the page is one of, if it is.
  std::optional<PeekState> PeekStateOf(content::WebContents* contents) const;
  bool IsPeek(content::WebContents* contents) const;
  // Has a card show the page of a tab that isn't active, with its peek's.
  void SetCardPage(content::WebContents* contents);
  bool IsCardPage(content::WebContents* contents) const {
    return contents &&
           (contents == card_page_.get() || contents == card_peek_.get());
  }
  void LeaveCardPage();
  // Has the picture of the page on the card, and what's behind that, be as it
  // looks once it's done changing.
  void LookAnew(content::WebContents* contents);
  // As the window goes to `next`, keeps the pages it shows for them to go, once
  // DidGoToPage() says how.
  void KeepLeftPages(content::WebContents* next);
  void DropLeftPages();

  const raw_ptr<FiberBrowserWindow> window_;
  std::unique_ptr<UiOverlay> overlay_;
  std::unique_ptr<OmniboxUI> omnibox_ui_;
  std::unique_ptr<FiberLocationBar> location_bar_;
  int32_t last_extension_window_id_ = 0;
  bool has_passthrough_ = false;
  bool shows_controls_ = true;
  // Null until the window is open, and once it has closed.
  raw_ptr<TabIndexSource> tab_index_source_ = nullptr;
  std::unique_ptr<FiberDownloads> downloads_;
  std::unique_ptr<FiberExtensionsToolbar> extensions_toolbar_;
  raw_ptr<content::WebContents> contents_ = nullptr;
  // Those of `contents_`, and where they put it.
  base::WeakPtr<content::WebContents> devtools_;
  DevToolsContentsResizingStrategy devtools_strategy_;
  // The split's pages and the peek's and its lower tab's, while they show.
  std::optional<SplitState> split_;
  std::optional<PeekState> peek_;
  // Each of the window's peeks, after its lower tab.
  std::vector<std::pair<tabs::TabHandle, tabs::TabHandle>> peek_pairs_;
  // The tabs of all of the window's peeks, and of the one on show, or 0.
  std::vector<int32_t> peek_tabs_;
  int32_t peek_tab_ = 0;
  gfx::Rect peek_bounds_;
  // Whose pages are being swiped between, until that's over one way or the
  // other, and which way. Once it lands, the last waits for the page to show.
  base::WeakPtr<content::WebContents> swiped_;
  bool swipes_back_ = false;
  std::unique_ptr<HistorySwipeNavigation> swipe_navigation_;
  // The page a peek was over, until the peek, expanded, has grown over it.
  base::WeakPtr<content::WebContents> retiring_page_;
  // Pages the user has left that still show, on their way out, and where they
  // were.
  struct LeftPage {
    base::WeakPtr<content::WebContents> contents;
    PagesView::Page::Place place;
  };
  std::vector<LeftPage> left_pages_;
  // Whether nothing has said how they go.
  bool left_pages_wait_ = false;
  // Those that came in their place, and the area they came to.
  std::vector<base::WeakPtr<content::WebContents>> came_pages_;
  gfx::Rect came_to_;
  scoped_refptr<CardPicture> closed_picture_;
  std::unique_ptr<CardPictures> pictures_;
  // The page of another tab, shown on its card while the window is back from
  // the active one's, and that of the peek over it.
  base::WeakPtr<content::WebContents> card_page_;
  base::WeakPtr<content::WebContents> card_peek_;
  // Those that TakePicture() has yet to be done with.
  std::vector<base::WeakPtr<content::WebContents>> drawing_pages_;
  base::OneShotTimer looks_anew_;
  std::vector<int32_t> in_sight_;
  // Those that FreshenPictures() has been through, as large as the pages were.
  std::set<int32_t> freshened_;
  gfx::Size freshened_at_;
  base::OneShotTimer freshens_;
  // The tab whose picture is behind the cards, or 0.
  int32_t backdrop_tab_ = 0;
  base::OneShotTimer renews_backdrop_;
  base::WeakPtrFactory<WindowUI> weak_factory_{this};
};

}  // namespace fiber

#endif  // FIBER_BROWSER_WINDOW_WINDOW_UI_H_
