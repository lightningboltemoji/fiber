#ifndef FIBER_BROWSER_OVERLAY_UI_OVERLAY_H_
#define FIBER_BROWSER_OVERLAY_UI_OVERLAY_H_

#include <memory>
#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "base/functional/callback.h"
#include "base/memory/raw_ptr.h"
#include "base/memory/weak_ptr.h"
#include "fiber/browser/dialogs/prompt_ui.h"
#include "fiber/browser/downloads/download_state.h"
#include "fiber/browser/overlay/ui_surface.h"
#include "fiber/browser/pins/pinned_tabs.h"
#include "fiber/browser/profiles/profile_switcher_ui.h"
#include "fiber/browser/window/address_bar.h"
#include "fiber/browser/window/tab_state.h"
#include "fiber/frontend/fiber_ui.h"
#include "ui/gfx/geometry/rect.h"
#include "ui/gfx/geometry/size.h"

class SkBitmap;

class SadTab;

namespace gfx {
class Range;
}

namespace ui {
class KeyEvent;
class MouseEvent;
class ScrollEvent;
}  // namespace ui

namespace fiber {

struct ColumnMove;
class FrameLog;
class OverlayExtensions;
class OverlayExtensionWindow;
class OverlayFindBar;
class OverlayOmnibox;
class OverlayPage;
class OverlayPopup;
class OverlayProfileSwitcher;
class OverlayPrompt;
class OverlayTabIndex;
class OverlayTabs;
class PagesView;
struct MenuItem;
struct PageSnapshot;
struct PromptContent;

// Fiber's UI over a window: gives what's drawn in Rust (fiber_ui.h) what Chrome
// has for it to show, and the window's input first, and has the browser do what
// the user does in it.
class UiOverlay {
 public:
  class Delegate {
   public:
    // The UI is done with the keyboard.
    virtual void FocusPage() = 0;
    // Gives the active tab the keyboard as when it's switched to, which opens
    // the omnibar on a New Tab page.
    virtual void RestoreFocus() = 0;
    // The user closed the omnibar without going anywhere. Returns whether that
    // closes the tab it was for.
    virtual bool DropNewTab() = 0;
    // A key pressed in the UI that it has no use for, e.g. a shortcut. Returns
    // whether it did something.
    virtual bool ProcessUnusedKey(const ui::KeyEvent& event) = 0;
    virtual void DidShowTabs() = 0;
    virtual void DidHideTabs() = 0;
    // Puts the page in front in `card`, or just where it is if that's null, and
    // covers the one behind it `cover` of the way, from 0 to 1.
    virtual void PlacePeek(const FiberUiPanel* card, float cover) = 0;
    // Puts the page that far right of where it is.
    virtual void PlaceSwipe(float x) = 0;
    // Puts the pages that came to an area of the window in `front`, and the
    // ones they took the place of in `left`, or for null, where they belong,
    // with the latter gone. See fiber_ui_column().
    virtual void PlaceColumn(const FiberUiPanel* front,
                             const FiberUiPanel* left) = 0;
    // Puts what the window shows of the active tab, of the one that
    // ShowPageOf() was last called for, and on the right of a split, in these,
    // or for null, where they belong, without the second. See fiber_ui_back().
    virtual void PlaceBack(const FiberUiPanel* active,
                           const FiberUiPanel* shown,
                           const FiberUiPanel* split) = 0;
    // Draws these, or none, with the pages. See fiber_ui_cards().
    virtual void ShowCards(base::span<const FiberUiCard> cards) = 0;
    // The tabs whose pictures the next ones may be of, or none, and of those
    // the ones whose cards are in sight, or would be with another key.
    virtual void SetNearTabs(base::span<const int32_t> tabs,
                             base::span<const int32_t> in_sight) = 0;
    // Shows the page of a tab that isn't active, or no longer any other.
    virtual void ShowPageOf(int32_t tab) = 0;
    // Has what's behind the cards be of the tab's page.
    virtual void SetBackdropOf(int32_t tab) = 0;
    // The user did one of FIBER_UI_SELECT_TAB on, but for those that are the
    // overlay's.
    virtual void HandleTabEvent(const FiberUiEvent& event) = 0;

   protected:
    virtual ~Delegate() = default;
  };

  // What there is to say of a page that crashed.
  struct Crash {
    std::string title;
    std::string message;
    std::vector<std::string> suggestions;
    std::string code;
    std::string button;
    std::string help;
  };

  // What a text field that has the keyboard is for.
  enum class Field { kNone, kText, kAddress, kPassword };

  // `delegate` owns `pages`. Both outlive this.
  UiOverlay(PagesView& pages, Delegate* delegate);
  UiOverlay(const UiOverlay&) = delete;
  UiOverlay& operator=(const UiOverlay&) = delete;
  ~UiOverlay();

  // Null until there's a GPU to draw it with.
  FiberUi* ui() const { return ui_; }
  UiSurface& surface() const { return *surface_; }
  FrameLog* frame_log() const { return frame_log_.get(); }
  base::WeakPtr<UiOverlay> GetWeakPtr() { return weak_factory_.GetWeakPtr(); }

  // Stays in front of a page that was just added to the window.
  void StackAtTop();
  void Close();
  bool HasTab(int32_t tab) const;

  void SetTabs(std::vector<TabState> tabs, int32_t active);
  // By the tabs' handles, 0 for none.
  void SetSplit(int32_t left, int32_t right);
  // By the tabs' handles: each peek after the tab it's over.
  void SetPeeks(std::vector<std::pair<int32_t, int32_t>> peeks);
  // The one on show, or 0. `how` is one of FIBER_UI_AT_ONCE on.
  void SetPeek(int32_t tab,
               int how,
               const gfx::Rect& page,
               const gfx::Rect& card);
  void SetPeekSnapshot(const SkBitmap& snapshot);
  // A swipe to another page, by the fingers that are on the touchpad.
  // FIBER_UI_SWIPED says what comes of it.
  void BeginSwipe(bool back);
  // The pages before and after this one, which a swipe could go to next, or
  // null. The UI gets them ready to be drawn.
  void SetSwipePages(scoped_refptr<const PageSnapshot> before,
                     scoped_refptr<const PageSnapshot> after);
  // The page it landed on shows, or it's over anyway.
  void EndSwipe();
  // `area` shows other pages than before, which are on their way there. `how`
  // is one of FIBER_UI_SWITCHED on. See fiber_ui_move_column().
  void MoveColumn(const ColumnMove& move, const gfx::Rect& area);
  void StopColumn();
  // See fiber_ui_set_new_tab_from().
  void SetNewTabFrom(int32_t tab);
  // Has the delegate put a peek's page where its card is.
  void PlacePeek();
  // Has the delegate put the pages where the column has them.
  void PlaceColumn();
  // Whether the window is back from its page, or on its way there or home.
  bool StepsBack() const { return backdrop_.has_value(); }
  int32_t BackdropTab() const { return backdrop_.value_or(0); }
  // How many pixels a point of a page has on its card.
  float GetCardScale();
  // Has the delegate put the pages where the cards are.
  void PlaceCards();
  void TellNearTabs();
  // Has the next frame do so, as their pictures have changed.
  void RedrawCards();
  // The title and icon of what a card is of.
  std::pair<std::u16string, gfx::Image> GetFace(const FiberUiCard& card) const;
  void SetPageDrawn(int32_t tab);
  void SetPins(const std::vector<PinState>& pins,
               const std::vector<ShelfState>& shelves);
  void SetIncognito(bool incognito);
  // Where the active tab's page is, and what goes over it.
  void SetPage(const gfx::Rect& bounds, int corner_radius);
  void SetLoading(bool loading, double progress);
  // Null has it go at once.
  void SetStatus(const std::u16string* text);
  void SetDownloads(std::vector<DownloadState> downloads);
  // In place of anything else, if the user asked for it.
  void ShowOmnibar(bool user_initiated);
  bool ShowsOmnibar() const { return shown_ == Shown::kOmnibar; }
  bool ShowsTabs() const { return shown_ == Shown::kTabs; }
  bool ShowsPalette() const { return shown_ == Shown::kPalette; }
  void ToggleTabs();
  // Now, rather than with the next frame.
  void SendTabs();
  // The tabs, to go through `recent` for as long as Control is held, `by` on
  // from its first, the active tab. See fiber_ui_hold_tabs().
  void HoldTabs(const std::vector<int32_t>& recent, int by);
  bool HoldsTabs() const { return holds_tabs_; }
  void StepHeldTabs(int by);
  // Its page still shows, though another tab is active.
  void KeepPage(int32_t tab);
  // The command palette, with those of FIBER_UI_NEW_TAB_COMMAND on, as bits,
  // that can run.
  void ShowPalette(int commands);
  // What the palette searches, which outlives this or is taken away with null.
  void SetTabIndex(OverlayTabIndex* index);
  void TabIndexChanged(bool is_text);
  // FIBER_UI_CLOSE_WINDOW or FIBER_UI_CLOSE_PEEK: says that pressing its key
  // again does that. Returns whether it was saying so already.
  bool ConfirmByPressingAgain(int action);
  bool SaysPressAgain(int action) const;
  void ShowOpenedTab(int32_t tab, int32_t opener);
  // That the active tab has key passthrough.
  void ShowPassthrough(bool shown);
  // FIBER_UI_THE_PAGE to FIBER_UI_CRASHED, the last of them with `sad_tab`.
  void SetStandIn(int kind, SadTab* sad_tab);
  // See fiber_ui_set_split_sides().
  void SetSplitSides(const gfx::Rect& gap, const gfx::Rect& other, int kind);
  // Whether a page is in full screen by itself, where there are no tabs to
  // show.
  void SetPageAlone(bool alone);
  // For a window with one, which none of the omnibar, tabs and palette shows
  // in.
  void SetAddressBar(const AddressBar& bar);
  // The tabs, with the list of downloads open.
  void ShowDownloads();
  // See WindowUI::ShowPrompt().
  std::unique_ptr<PromptUI> ShowPrompt(const PromptContent& content,
                                       std::optional<int32_t> tab_id,
                                       PromptUI::EndedCallback ended);
  void RemovePrompt(OverlayPrompt* prompt);
  // See WindowUI::ShowProfileSwitcher().
  std::unique_ptr<ProfileSwitcherUI> ShowProfileSwitcher(
      const ProfileSwitcherContent& content,
      ProfileSwitcherUI::Delegate* delegate);
  // Closes it, if it's the one that's up.
  void RemoveProfileSwitcher(OverlayProfileSwitcher* switcher);
  // Has the pointer and the keyboard, though the page keeps the focus, until
  // it closes. Then runs `closed`, with the ID of the item the user chose, or
  // nullopt. `at` is in the screen.
  void ShowMenu(const std::vector<MenuItem>& items,
                const gfx::Point& at,
                base::OnceCallback<void(std::optional<int> item_id)> closed);
  void UpdateMenuItem(int id,
                      const std::u16string& title,
                      bool enabled,
                      bool hidden);
  void CloseMenu();

  // Null as it goes.
  void SetOmnibox(OverlayOmnibox* omnibox) { omnibox_ = omnibox; }
  void SetFindBar(OverlayFindBar* bar) { find_bar_ = bar; }
  void SetExtensions(OverlayExtensions* extensions);
  void SetPopup(OverlayPopup* popup) { popup_ = popup; }
  // And the tabs, if it opened from them.
  void ClosePopup();
  void AddExtensionWindow(OverlayExtensionWindow* window);
  void RemoveExtensionWindow(OverlayExtensionWindow* window);
  void AddPage(OverlayPage* page) { pages_.push_back(page); }
  void RemovePage(OverlayPage* page) { std::erase(pages_, page); }
  // Opens the tabs with the menu of extensions, or closes them.
  void ToggleExtensionsMenu();
  void TakeFocus();
  // From a popup, for the tabs or else the page.
  void TakeFocusBack();
  // Where the pointer last was, in the window.
  const gfx::Point& pointer() const { return pointer_; }
  // Of the last mouse event, for where a click opens a page.
  int click_flags() const { return click_flags_; }
  // Of the mouse, where the pointer is, though it's still down.
  void ReleaseButton();
  gfx::Point ToScreen(const gfx::Point& in_window) const;
  float scale() const { return scale_; }
  // By the omnibar, the tabs or the like.
  bool IsCovered() const { return shown_ != Shown::kNothing; }
  // Asks for frames until the UI has had nothing to draw for a while. It says
  // itself when it has, so this is for what it hasn't been told of yet.
  void StartFrames();
  // Has the browser do what the user did since the last call.
  void HandleUiEvents();

  // Called by its surface.
  void OnFrame();
  void OnFocusChanged(UiSurface::Focus gained, UiSurface::Focus lost);
  // These handle the events that are the UI's. `is_over_page` is whether it's
  // an extension's page over the UI that the event is for.
  void OnMouseEvent(ui::MouseEvent& event, bool is_over_page);
  void OnScrollEvent(ui::ScrollEvent& event, bool is_over_page);
  void OnKeyEvent(ui::KeyEvent& event);
  void OnAltChanged(bool is_held);
  void OnControlReleased();
  bool IsControlDown() const;
  // A node of fiber_ui_nodes(), for a screen reader.
  void PressNode(uint64_t node, bool is_right_button);

  // The text field with the keyboard, for the input method and the clipboard.
  Field GetField() const;
  // In the window.
  std::optional<gfx::Rect> GetCaret() const;
  // What the input method is composing there, and the selection in it.
  void Compose(const std::u16string& text, const gfx::Range& selection);
  // What's in it, unless it's a password, and what's selected of that.
  std::u16string GetText(gfx::Range* selection) const;
  void SelectText(const gfx::Range& range);
  // In place of what it was composing, or what's selected.
  void InsertText(const std::u16string& text);
  // Copies what's selected, and takes it out if `cuts`.
  void Copy(bool cuts);
  void Paste();
  // Has the UI do what a key does, as fiber_ui_key() has it, or what one does
  // with the shortcuts' modifier.
  void PressKey(const char* key, bool command, bool shift);
  void PressShortcut(const char* key, bool shift);

 private:
  enum class Shown {
    kNothing = FIBER_UI_SHOW_NOTHING,
    kOmnibar = FIBER_UI_SHOW_OMNIBAR,
    kTabs = FIBER_UI_SHOW_TABS,
    kProfiles = FIBER_UI_SHOW_PROFILES,
    kPalette = FIBER_UI_SHOW_PALETTE,
  };

  // See fiber_ui_new().
  static void OnUiChanged(void* overlay);
  static void Wake(void* overlay);

  // Has the UI and its buffers fit the window. Returns whether there are any.
  bool UpdateSize();
  // What would hold up the first time that the tabs open.
  void GetTabsReady();
  // Has the UI show what this does, with what it needs for that.
  void ShowInUi();
  // Has the UI show that instead of what it shows, and moves the focus.
  void Show(Shown shown);
  void LetGoOfSwipe();
  // Copies, cuts or pastes, if that's what the key does.
  bool HandleClipboardKey(const ui::KeyEvent& event);
  // One of FIBER_UI_CUT on.
  void Edit(int edit);
  // Takes the focus if something that covers the window doesn't have it.
  void KeepFocus();
  // Whether the UI shows any tabs, and so has to have them.
  bool ListsTabs() const;
  // Draws them again if they're on show.
  void UpdateList();
  void SendPage();
  void SendStandIn();
  // As the user does, back to the tab.
  void CloseByUser();
  // Moves the focus to a prompt that has come, or back from one that has gone.
  void UpdatePrompt();
  // Once the page has taken the focus, if it's about to.
  void FocusPromptSoon();
  // Shows the UI's cursor while the pointer is over it, and then the page's.
  void UpdateCursor(bool is_over_ui);
  void OnMenuClosed(std::optional<int> item_id);
  const raw_ptr<Delegate> delegate_;
  raw_ptr<FiberUi> ui_ = nullptr;

  Shown shown_ = Shown::kNothing;
  // Whether the tabs are open for as long as Control is held.
  bool holds_tabs_ = false;
  // Whether the user is doing something in the UI, so that a page taking the
  // focus is that thing's result.
  bool handling_input_ = false;

  const std::unique_ptr<OverlayTabs> tabs_;
  // Whether the UI had a place for a peek as it last drew.
  bool placed_peek_ = false;
  // And likewise for a swipe, and whether fingers still have it.
  bool placed_swipe_ = false;
  bool holds_swipe_ = false;
  scoped_refptr<const PageSnapshot> before_;
  scoped_refptr<const PageSnapshot> after_;
  // Likewise for the column.
  bool placed_column_ = false;
  // The tab whose page is behind the cards, or 0 for none yet, while there are
  // any.
  std::optional<int32_t> backdrop_;
  bool shows_cards_ = false;
  bool redraws_cards_ = false;
  // If it's asked for.
  const std::unique_ptr<FrameLog> frame_log_;
  std::vector<raw_ptr<OverlayPrompt>> prompts_;
  int32_t last_prompt_id_ = 0;
  bool shows_passthrough_ = false;
  // The one over the page, or 0.
  int32_t shown_prompt_ = 0;
  // Whether it's to have the focus, which it loses only to a click on the page.
  bool prompt_has_focus_ = false;
  raw_ptr<OverlayTabIndex> tab_index_ = nullptr;
  int palette_commands_ = 0;
  // The one that's up.
  raw_ptr<OverlayProfileSwitcher> profile_switcher_ = nullptr;
  raw_ptr<OverlayOmnibox> omnibox_ = nullptr;
  raw_ptr<OverlayFindBar> find_bar_ = nullptr;
  raw_ptr<OverlayExtensions> extensions_ = nullptr;
  // The one that's open.
  raw_ptr<OverlayPopup> popup_ = nullptr;
  std::vector<raw_ptr<OverlayExtensionWindow>> extension_windows_;
  // The popup's and the extension windows', over the UI.
  std::vector<raw_ptr<OverlayPage>> pages_;
  // The extension whose popup the button being pressed closed, which that press
  // isn't to open again.
  std::string closed_popup_;
  gfx::Point pointer_;
  int click_flags_ = 0;
  // Set while a menu is open.
  base::OnceCallback<void(std::optional<int>)> menu_closed_;
  gfx::Rect page_bounds_;
  int page_corner_radius_ = 0;
  int stand_in_ = 0;
  int32_t new_tab_from_ = 0;
  gfx::Rect split_gap_;
  gfx::Rect split_other_;
  int split_stand_in_ = 0;
  bool is_page_alone_ = false;
  AddressBar address_bar_;
  std::optional<Crash> crash_;
  bool loading_ = false;
  double load_progress_ = 1;
  // Whether fingers are scrolling.
  bool scrolling_ = false;

  gfx::Size size_;
  float scale_ = 0;
  bool running_ = false;
  int idle_frames_ = 0;

  // Hears from it only while the rest is here.
  std::unique_ptr<UiSurface> surface_;

  base::WeakPtrFactory<UiOverlay> weak_factory_{this};
};

}  // namespace fiber

#endif  // FIBER_BROWSER_OVERLAY_UI_OVERLAY_H_
