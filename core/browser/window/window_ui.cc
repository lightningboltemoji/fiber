#include "fiber/browser/window/window_ui.h"

#include <algorithm>
#include <utility>

#include "base/containers/fixed_flat_map.h"
#include "base/functional/bind.h"
#include "base/strings/utf_string_conversions.h"
#include "base/task/sequenced_task_runner.h"
#include "chrome/app/chrome_command_ids.h"
#include "chrome/browser/profiles/profile.h"
#include "chrome/browser/ui/browser_window/public/browser_window_interface.h"
#include "chrome/browser/ui/find_bar/find_bar.h"
#include "chrome/browser/ui/sad_tab.h"
#include "chrome/browser/ui/tabs/tab_strip_model.h"
#include "components/tabs/public/tab_interface.h"
#include "content/public/browser/navigation_controller.h"
#include "content/public/browser/render_widget_host_view.h"
#include "content/public/browser/web_contents.h"
#include "fiber/browser/downloads/fiber_downloads.h"
#include "fiber/browser/extensions/fiber_extensions_toolbar.h"
#include "fiber/browser/find_bar/fiber_find_bar.h"
#include "fiber/browser/overlay/overlay_extension_window.h"
#include "fiber/browser/overlay/overlay_extensions.h"
#include "fiber/browser/overlay/overlay_find_bar.h"
#include "fiber/browser/overlay/overlay_omnibox.h"
#include "fiber/browser/overlay/overlay_tab_index.h"
#include "fiber/browser/overlay/ui_surface.h"
#include "fiber/browser/palette/tab_index_source.h"
#include "fiber/browser/pins/pinned_tabs.h"
#include "fiber/browser/swipe/history_swipe_navigation.h"
#include "fiber/browser/swipe/page_snapshots.h"
#include "fiber/browser/window/fiber_browser_window.h"
#include "fiber/browser/window/fiber_location_bar.h"
#include "fiber/browser/window/page_thumbnail.h"
#include "fiber/browser/window/tab_state.h"
#include "fiber/frontend/fiber_ui.h"

namespace fiber {

namespace {

// The palette's, but for the one that isn't Chrome's.
constexpr auto kPaletteCommands = base::MakeFixedFlatMap<int, int>({
    {FIBER_UI_NEW_TAB_COMMAND, IDC_NEW_TAB},
    {FIBER_UI_PRINT_COMMAND, IDC_PRINT},
    {FIBER_UI_NEW_WINDOW_COMMAND, IDC_NEW_WINDOW},
    {FIBER_UI_NEW_INCOGNITO_WINDOW_COMMAND, IDC_NEW_INCOGNITO_WINDOW},
    {FIBER_UI_SAVE_PAGE_COMMAND, IDC_SAVE_PAGE},
    {FIBER_UI_HISTORY_COMMAND, IDC_SHOW_HISTORY},
    {FIBER_UI_DOWNLOADS_COMMAND, IDC_SHOW_DOWNLOADS},
    {FIBER_UI_BOOKMARKS_COMMAND, IDC_SHOW_BOOKMARK_MANAGER},
    {FIBER_UI_EXTENSIONS_COMMAND, IDC_MANAGE_EXTENSIONS},
    {FIBER_UI_DELETE_DATA_COMMAND, IDC_CLEAR_BROWSING_DATA},
    {FIBER_UI_SWITCH_PROFILE_COMMAND, IDC_SHOW_AVATAR_MENU},
    {FIBER_UI_SETTINGS_COMMAND, IDC_OPTIONS},
});

// The least that docked DevTools take beside the page (its InspectorView.ts),
// with what's between them.
gfx::Size MinDevToolsSize(devtools::DockSide side) {
  switch (side) {
    case devtools::DockSide::kBottom:
      return gfx::Size(0, 73);
    case devtools::DockSide::kRight:
      return gfx::Size(251, 0);
    default:
      return gfx::Size();
  }
}

}  // namespace

WindowUI::WindowUI(FiberBrowserWindow* window) : window_(window) {}

WindowUI::~WindowUI() = default;

void WindowUI::DestroyUi() {
  extensions_toolbar_.reset();
  downloads_.reset();
  swipe_navigation_.reset();
  location_bar_.reset();
  omnibox_ui_.reset();
  overlay_.reset();
}

void WindowUI::Open() {
  OpenWindow();
  overlay_ = std::make_unique<UiOverlay>(GetPages(), this);
  omnibox_ui_ = std::make_unique<OverlayOmnibox>(overlay_->GetWeakPtr());
  location_bar_ =
      std::make_unique<FiberLocationBar>(window_, omnibox_ui_.get());
  tab_index_source_ = TabIndexSource::AddWindow(window_);
  auto* index = static_cast<OverlayTabIndex*>(tab_index_source_->index());
  index->AddOverlay(overlay_->GetWeakPtr());
  overlay_->SetTabIndex(index);
  extensions_toolbar_ = std::make_unique<FiberExtensionsToolbar>(
      window_->browser(),
      std::make_unique<OverlayExtensions>(overlay_->GetWeakPtr()));
  downloads_ = std::make_unique<FiberDownloads>(
      window_->browser(),
      base::BindRepeating(&UiOverlay::SetDownloads,
                          base::Unretained(overlay_.get())));
}

void WindowUI::Close() {
  overlay_->SetTabIndex(nullptr);
  tab_index_source_ = nullptr;
  TabIndexSource::RemoveWindow(window_);
  CloseWindow();
}

int WindowUI::GetPaletteCommands() const {
  int commands = window_->CanStartKeyPassthrough()
                 << FIBER_UI_KEY_PASSTHROUGH_COMMAND;
  for (const auto& [command, id] : kPaletteCommands) {
    commands |= window_->IsCommandEnabled(id) << command;
  }
  return commands;
}

void WindowUI::RunPaletteCommand(int command) {
  if (command == FIBER_UI_KEY_PASSTHROUGH_COMMAND) {
    window_->SetKeyPassthrough(true);
  } else {
    window_->ExecuteCommand(kPaletteCommands.at(command),
                            WindowOpenDisposition::kCurrentTab);
  }
}

void WindowUI::ReleaseBrowser() {
  extensions_toolbar_.reset();
  downloads_.reset();
}

LocationBar* WindowUI::GetLocationBar() const {
  return location_bar_.get();
}

std::unique_ptr<FindBar> WindowUI::CreateFindBar() {
  return std::make_unique<FiberFindBar>(
      window_, std::make_unique<OverlayFindBar>(overlay_->GetWeakPtr()));
}

bool WindowUI::BeginHistorySwipe(content::WebContents* contents, bool back) {
  if (contents != contents_ || swiped_ || !overlay_->ui()) {
    return false;
  }
  swipe_navigation_.reset();
  swiped_ = contents->GetWeakPtr();
  swipes_back_ = back;
  overlay_->BeginSwipe(back, PageSnapshotAtOffset(contents, back ? -1 : 1));
  return true;
}

void WindowUI::PlaceSwipe(float x) {
  GetPages().Slide(contents_, x);
}

void WindowUI::FinishHistorySwipe(bool landed) {
  content::WebContents* contents = swiped_.get();
  swiped_ = nullptr;
  if (!landed || !contents) {
    overlay_->EndSwipe();
    return;
  }
  // `this` owns it.
  swipe_navigation_ = std::make_unique<HistorySwipeNavigation>(
      contents, base::BindOnce(
                    [](WindowUI* ui) {
                      ui->swipe_navigation_.reset();
                      ui->overlay_->EndSwipe();
                    },
                    base::Unretained(this)));
  content::NavigationController& controller = contents->GetController();
  if (swipes_back_ ? controller.CanGoBack() : controller.CanGoForward()) {
    swipes_back_ ? controller.GoBack() : controller.GoForward();
  }
}

void WindowUI::WillNavigate(content::WebContents* contents) {
  // The page being left, for a swipe back or forward to it.
  CapturePageSnapshot(contents);
}

void WindowUI::SetContents(content::WebContents* contents) {
  const bool changed = contents != contents_;
  if (changed) {
    swiped_ = nullptr;
    swipe_navigation_.reset();
    overlay_->EndSwipe();
  }
  contents_ = contents;
  PlacePages();
  if (changed && contents &&
      (overlay_->ShowsOmnibar() || overlay_->ShowsPalette())) {
    // They were for the page before. A New Tab page opens its own.
    overlay_->Close();
  }
}

void WindowUI::SetSplit(const std::optional<SplitState>& split) {
  split_ = split && split->other ? split : std::nullopt;
  overlay_->SetSplit(split ? split->left->GetHandle().raw_value() : 0,
                     split ? split->right->GetHandle().raw_value() : 0);
  PlacePages();
}

void WindowUI::SetDevTools(content::WebContents* devtools,
                           const DevToolsContentsResizingStrategy& strategy) {
  content::RenderWidgetHostView* view =
      devtools_ && !devtools ? devtools_->GetRenderWidgetHostView() : nullptr;
  if (view && view->HasFocus()) {
    // Or views gives the page the focus as Tab does, which selects what's in
    // the page's field.
    FocusPage();
  }
  devtools_ = devtools ? devtools->GetWeakPtr() : nullptr;
  devtools_strategy_.CopyFrom(strategy);
  SetRoomForDevTools(devtools ? MinDevToolsSize(strategy.dock_side())
                              : gfx::Size());
  PlacePages();
}

void WindowUI::SetPeeks(const std::vector<PeekState>& peeks) {
  std::vector<int32_t> tabs;
  std::vector<std::pair<int32_t, int32_t>> pairs;
  for (const PeekState& peek : peeks) {
    tabs.push_back(peek.peek->GetHandle().raw_value());
    pairs.emplace_back(peek.lower->GetHandle().raw_value(), tabs.back());
  }
  overlay_->SetPeeks(std::move(pairs));

  auto shown = std::ranges::find_if(peeks, &PeekState::is_shown);
  const bool shows = shown != peeks.end();
  const int32_t tab = shows ? shown->peek->GetHandle().raw_value() : 0;
  int how = FIBER_UI_AT_ONCE;
  if (shows && IsVisible() && !std::ranges::contains(peek_tabs_, tab)) {
    how = FIBER_UI_OPENED;
  } else if (!shows && peek_tab_ && !std::ranges::contains(tabs, peek_tab_)) {
    tabs::TabInterface* active =
        window_->browser()->GetTabStripModel()->GetActiveTab();
    how = active && active->GetHandle().raw_value() == peek_tab_
              ? FIBER_UI_EXPANDED
              : FIBER_UI_CLOSED;
  }
  retiring_page_ = how == FIBER_UI_EXPANDED && peek_
                       ? peek_->lower->GetContents()->GetWeakPtr()
                       : nullptr;
  peek_tabs_ = std::move(tabs);
  peek_ = shows ? std::optional(*shown) : std::nullopt;
  const bool changed = std::exchange(peek_tab_, 0) != tab;
  PlacePages();
  peek_tab_ = tab;
  if (changed) {
    SendPeek(how);
  }
}

void WindowUI::SendPeek(int how) {
  peek_bounds_ = ShowsPeek() ? GetPages().BoundsOf(peek_->peek->GetContents())
                             : gfx::Rect();
  overlay_->SetPeek(shows_controls_ ? peek_tab_ : 0, how,
                    gfx::Rect(GetPages().GetSize()), peek_bounds_);
}

void WindowUI::WillClosePeek(int32_t tab_id, const SkBitmap& snapshot) {
  overlay_->SetPeekSnapshot(snapshot);
}

void WindowUI::PlacePeek(const FiberUiPanel* card, float cover) {
  if (!card && retiring_page_) {
    retiring_page_ = nullptr;
    PlacePages();
  }
  content::WebContents* front =
      peek_ ? peek_->peek->GetContents() : contents_.get();
  GetPages().Transform(front, card);
  // Closed, the page it was over is the active tab's already.
  content::WebContents* behind = peek_            ? peek_->lower->GetContents()
                                 : retiring_page_ ? retiring_page_.get()
                                                  : contents_.get();
  GetPages().Cover(behind, cover);
}

void WindowUI::PlacePages() {
  using Place = PagesView::Page::Place;
  std::vector<PagesView::Page> pages;
  if (contents_) {
    if (ShowsSplit()) {
      pages.push_back({split_->left->GetContents(), Place::kLeft});
      pages.push_back({split_->right->GetContents(), Place::kRight});
    } else if (ShowsPeek()) {
      pages.push_back({peek_->lower->GetContents(), Place::kWhole});
      pages.push_back({peek_->peek->GetContents(), Place::kPeek});
    } else if (retiring_page_ && retiring_page_.get() != contents_) {
      pages.push_back({retiring_page_.get(), Place::kWhole});
      pages.push_back({contents_, Place::kFront});
    } else {
      pages.push_back({contents_, Place::kWhole});
    }
    if (devtools_) {
      pages.push_back({devtools_.get(), Place::kDevTools});
    }
  }
  GetPages().SetPages(pages, split_ ? split_->ratio : 0.5,
                      devtools_ ? contents_.get() : nullptr,
                      devtools_strategy_);
  // WebView makes the widget each page's source as it takes it.
  for (const PagesView::Page& page : pages) {
    page.contents->SetColorProviderSource(window_);
  }
  overlay_->StackAtTop();
  OnPagesPlaced();
}

void WindowUI::OnPagesPlaced() {
  if (overlay_) {
    const bool in_peek = ShowsPeek() && peek_->peek->GetContents() == contents_;
    overlay_->SetPage(GetPages().BoundsOf(contents_),
                      in_peek ? PagesView::kPeekCornerRadius : 0);
    SendSplit();
    if (peek_tab_ && ShowsPeek() &&
        GetPages().BoundsOf(peek_->peek->GetContents()) != peek_bounds_) {
      SendPeek(FIBER_UI_AT_ONCE);
    }
  }
}

void WindowUI::SendSplit() {
  if (!ShowsSplit()) {
    overlay_->SetSplitSides(gfx::Rect(), gfx::Rect(), FIBER_UI_THE_PAGE);
    return;
  }
  content::WebContents* left = split_->left->GetContents();
  content::WebContents* right = split_->right->GetContents();
  const bool incognito = window_->browser()->GetProfile()->IsOffTheRecord();
  overlay_->SetSplitSides(GetPages().GetSplitGap(),
                          GetPages().BoundsOf(left == contents_ ? right : left),
                          !split_->other_is_new_tab_page ? FIBER_UI_THE_PAGE
                          : incognito                    ? FIBER_UI_INCOGNITO
                                                         : FIBER_UI_NEW_TAB);
}

void WindowUI::OnSplitDragged(double ratio) {
  window_->SetSplitRatio(ratio);
}

void WindowUI::SetLoading(bool loading, double progress) {
  overlay_->SetLoading(loading, progress);
}

void WindowUI::SetStatusText(const std::u16string& text) {
  overlay_->SetStatus(&text);
}

void WindowUI::HideStatusText() {
  overlay_->SetStatus(nullptr);
}

void WindowUI::SetPageState(const PageState& state) {
  UpdateTitle();
  overlay_->SetAddress(state.display_url,
                       window_->browser()->GetProfile()->IsOffTheRecord());
  has_passthrough_ = state.key_passthrough;
  overlay_->ShowPassthrough(has_passthrough_ && shows_controls_);
  const bool incognito = window_->browser()->GetProfile()->IsOffTheRecord();
  overlay_->SetStandIn(state.sad_tab         ? FIBER_UI_CRASHED
                       : !state.new_tab_page ? FIBER_UI_THE_PAGE
                       : incognito           ? FIBER_UI_INCOGNITO
                                             : FIBER_UI_NEW_TAB,
                       state.sad_tab);
}

void WindowUI::SetControlsVisible(bool visible) {
  if (std::exchange(shows_controls_, visible) != visible) {
    if (!visible) {
      overlay_->Close();
    }
    overlay_->SetPageAlone(!visible);
    PlacePages();
    if (peek_) {
      SendPeek(FIBER_UI_AT_ONCE);
    }
  }
  overlay_->ShowPassthrough(has_passthrough_ && shows_controls_);
  OnControlsVisibleChanged();
}

void WindowUI::SetTabs(const TabStripModel& model) {
  std::vector<TabState> tabs;
  for (int i = 0; i < model.count(); ++i) {
    tabs.push_back(TabStateFor(model.GetTabAtIndex(i)));
  }
  tabs::TabInterface* active = model.GetActiveTab();
  const int32_t active_id = active ? active->GetHandle().raw_value() : 0;
  // Opened in front, it's where the user is going. One that was there already
  // may become active under the tabs.
  const bool is_new = active && !overlay_->HasTab(active_id);
  overlay_->SetTabs(std::move(tabs), active_id);
  if (is_new && overlay_->ShowsTabs()) {
    overlay_->Close();
    RestoreFocus();
  }
  if (tab_index_source_) {
    tab_index_source_->TabsChanged();
  }
}

void WindowUI::SetPins(const std::vector<PinState>& pins,
                       const std::vector<ShelfState>& shelves) {
  overlay_->SetPins(pins, shelves);
}

void WindowUI::HandleTabEvent(const FiberUiEvent& event) {
  // Null only for a window without pins, where the UI offers none of what
  // needs it.
  PinnedTabs* pins = window_->pinned_tabs();
  switch (event.kind) {
    case FIBER_UI_SELECT_TAB:
      window_->SelectTab(event.tab);
      break;
    case FIBER_UI_CLOSE_TAB:
      window_->CloseTab(event.tab);
      break;
    case FIBER_UI_MOVE_TAB:
      window_->MoveTab(event.tab, event.index);
      break;
    case FIBER_UI_OPEN_PIN:
      window_->OpenPin(event.text);
      break;
    case FIBER_UI_RESET_PIN:
      pins->Reset(event.text);
      break;
    case FIBER_UI_MOVE_PIN:
      pins->Move(event.text, event.index);
      break;
    case FIBER_UI_PIN_TAB:
      pins->PinTab(event.tab);
      break;
    case FIBER_UI_UPDATE_PIN:
      pins->UpdateURL(event.text);
      break;
    case FIBER_UI_UNPIN:
      pins->Unpin(event.text);
      break;
    case FIBER_UI_ADD_SHELF:
      pins->AddShelf(base::UTF8ToUTF16(event.text));
      break;
    case FIBER_UI_RENAME_SHELF:
      pins->RenameShelf(event.shelf, base::UTF8ToUTF16(event.text));
      break;
    case FIBER_UI_REMOVE_SHELF:
      pins->RemoveShelf(event.shelf);
      break;
    case FIBER_UI_KEEP_TAB:
      pins->KeepTab(event.tab, event.shelf);
      break;
    case FIBER_UI_MOVE_PAGE:
      pins->MoveToShelf(event.text, event.shelf);
      break;
    case FIBER_UI_SPLIT_TAB:
      window_->SplitTab(event.tab, event.index);
      break;
    case FIBER_UI_SPLIT_COPY:
      window_->SplitCopyOfPin(event.text, event.index);
      break;
    case FIBER_UI_END_SPLIT:
      window_->EndSplit();
      break;
    case FIBER_UI_SWAP_SPLIT:
      window_->ReverseSplit();
      break;
    case FIBER_UI_SWIPED:
      FinishHistorySwipe(/*landed=*/event.index);
      break;
    case FIBER_UI_OPEN_DOWNLOAD:
      downloads_->Open(event.text);
      break;
    case FIBER_UI_SHOW_DOWNLOAD:
      downloads_->ShowInFolder(event.text);
      break;
    case FIBER_UI_DRAG_DOWNLOAD:
      // The drop takes the button's release, which the UI waits for.
      overlay_->ReleaseButton();
      // Later, as it runs a message loop of its own.
      base::SequencedTaskRunner::GetCurrentDefault()->PostTask(
          FROM_HERE,
          base::BindOnce(
              [](base::WeakPtr<FiberDownloads> downloads,
                 base::WeakPtr<UiOverlay> overlay, const std::string& guid) {
                if (downloads && overlay) {
                  downloads->Drag(guid, overlay->surface().GetView());
                }
              },
              downloads_->GetWeakPtr(), overlay_->GetWeakPtr(),
              std::string(event.text)));
      break;
    case FIBER_UI_PAUSE_DOWNLOAD:
      downloads_->Pause(event.text);
      break;
    case FIBER_UI_RESUME_DOWNLOAD:
      downloads_->Resume(event.text);
      break;
    case FIBER_UI_CANCEL_DOWNLOAD:
      downloads_->Cancel(event.text);
      break;
    case FIBER_UI_RETRY_DOWNLOAD:
      downloads_->Retry(event.text);
      break;
    case FIBER_UI_KEEP_DOWNLOAD:
      downloads_->Keep(event.text);
      break;
    case FIBER_UI_DELETE_DOWNLOAD:
      downloads_->Discard(event.text);
      break;
    case FIBER_UI_REMOVE_DOWNLOAD:
      downloads_->Remove(event.text);
      break;
    case FIBER_UI_CLEAR_DOWNLOADS:
      downloads_->Clear();
      break;
    case FIBER_UI_SHOW_DOWNLOADS:
      downloads_->ShowAll();
      break;
    case FIBER_UI_RUN_COMMAND:
      RunPaletteCommand(event.index);
      break;
    case FIBER_UI_REVEAL_TEXT:
      if (content::WebContents* contents =
              window_->SelectTabToReveal(event.tab)) {
        tab_index_source_->RevealText(contents, base::UTF8ToUTF16(event.text));
      }
      break;
    case FIBER_UI_BRING_BACK:
      tab_index_source_->Restore(
          window_->browser(), event.text,
          event.index < 0 ? std::nullopt : std::optional<size_t>(event.index));
      break;
    case FIBER_UI_END_PASSTHROUGH:
      window_->SetKeyPassthrough(false);
      break;
    case FIBER_UI_EXPAND_PEEK:
      window_->ExpandPeek(event.tab);
      break;
    case FIBER_UI_RELOAD_CRASHED:
      window_->PerformSadTabAction(SadTab::Action::kButton);
      break;
    case FIBER_UI_EXPLAIN_CRASH:
      window_->PerformSadTabAction(SadTab::Action::kHelpLink);
      break;
  }
}

std::unique_ptr<PromptUI> WindowUI::ShowPrompt(const PromptContent& content,
                                               std::optional<int32_t> tab_id,
                                               PromptUI::EndedCallback ended) {
  if (!tab_id) {
    Activate();
  }
  return overlay_->ShowPrompt(content, tab_id, std::move(ended));
}

std::unique_ptr<ProfileSwitcherUI> WindowUI::ShowProfileSwitcher(
    const ProfileSwitcherContent& content,
    ProfileSwitcherUI::Delegate* delegate) {
  Activate();
  return overlay_->ShowProfileSwitcher(content, delegate);
}

std::unique_ptr<ExtensionWindowUI> WindowUI::AddExtensionWindow(
    ExtensionWindowUI::Delegate* delegate) {
  // Its windows go with this one.
  return std::make_unique<OverlayExtensionWindow>(
      overlay_->GetWeakPtr(), ++last_extension_window_id_, this, delegate);
}

void WindowUI::DidOpenTab(tabs::TabInterface* tab, tabs::TabInterface* opener) {
  overlay_->ShowOpenedTab(tab->GetHandle().raw_value(),
                          opener->GetHandle().raw_value());
}

bool WindowUI::ConfirmCloseWindow() {
  return overlay_->ConfirmByPressingAgain(FIBER_UI_CLOSE_WINDOW);
}

bool WindowUI::ConfirmClosePeek() {
  return overlay_->SaysPressAgain(FIBER_UI_CLOSE_PEEK);
}

void WindowUI::PeekDidUseEscape() {
  overlay_->ConfirmByPressingAgain(FIBER_UI_CLOSE_PEEK);
}

void WindowUI::ShowCommandPalette() {
  if (!shows_controls_) {
    return;
  }
  overlay_->ShowPalette(GetPaletteCommands());
  if (tab_index_source_) {
    if (contents_) {
      tab_index_source_->ReadPageText(contents_);
    }
    tab_index_source_->UpdatePreviousSessions();
  }
}

bool WindowUI::IsActivePageFocused() const {
  content::RenderWidgetHostView* view =
      contents_ ? contents_->GetRenderWidgetHostView() : nullptr;
  return view && view->HasFocus();
}

bool WindowUI::IsHandlingClick() const {
  return overlay_->surface().IsMouseButtonDown();
}

void WindowUI::FocusPage() {
  window_->FocusWebContents();
}

void WindowUI::RestoreFocus() {
  window_->RestoreFocus();
}

void WindowUI::DidShowTabs() {
  CapturePageThumbnail(contents_, base::BindOnce(&UiOverlay::SetPageThumbnail,
                                                 overlay_->GetWeakPtr()));
  if (downloads_) {
    downloads_->OnShown();
  }
}

}  // namespace fiber
