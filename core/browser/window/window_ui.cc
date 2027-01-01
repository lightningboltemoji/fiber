#include "fiber/browser/window/window_ui.h"

#include <algorithm>
#include <utility>

#include "base/barrier_closure.h"
#include "base/containers/fixed_flat_map.h"
#include "base/functional/bind.h"
#include "base/no_destructor.h"
#include "base/strings/string_util.h"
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
#include "fiber/browser/column/came_from.h"
#include "fiber/browser/column/card_picture.h"
#include "fiber/browser/column/card_pictures.h"
#include "fiber/browser/column/column_move.h"
#include "fiber/browser/column/page_drawn.h"
#include "fiber/browser/column/page_pictures.h"
#include "fiber/browser/downloads/fiber_downloads.h"
#include "fiber/browser/extensions/fiber_extensions_toolbar.h"
#include "fiber/browser/find_bar/fiber_find_bar.h"
#include "fiber/browser/overlay/frame_log.h"
#include "fiber/browser/overlay/overlay_extension_window.h"
#include "fiber/browser/overlay/overlay_extensions.h"
#include "fiber/browser/overlay/overlay_find_bar.h"
#include "fiber/browser/overlay/overlay_omnibox.h"
#include "fiber/browser/overlay/overlay_tab_index.h"
#include "fiber/browser/overlay/ui_surface.h"
#include "fiber/browser/palette/tab_index_source.h"
#include "fiber/browser/peek/peek_look.h"
#include "fiber/browser/pins/pinned_tabs.h"
#include "fiber/browser/swipe/history_swipe_navigation.h"
#include "fiber/browser/swipe/page_snapshots.h"
#include "fiber/browser/window/address_bar.h"
#include "fiber/browser/window/fiber_browser_window.h"
#include "fiber/browser/window/fiber_location_bar.h"
#include "fiber/browser/window/tab_state.h"
#include "fiber/frontend/fiber_ui.h"
#include "ui/gfx/animation/animation.h"

namespace fiber {

namespace {

// That are out of sight, only for their picture.
constexpr size_t kMostDrawingPages = 6;
// After a page on a card last changed, as it loads.
constexpr base::TimeDelta kLookDelay = base::Milliseconds(300);
// After others were last in sight, as with an arrow held down, or were last
// another size.
constexpr base::TimeDelta kFreshenDelay = base::Milliseconds(60);
// Longer than the window takes to step back from a page.
constexpr base::TimeDelta kStepTime = base::Milliseconds(750);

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
  pictures_ = std::make_unique<CardPictures>(
      base::BindRepeating(
          [](WindowUI* ui, int32_t tab_id) -> content::WebContents* {
            tabs::TabInterface* tab = tabs::TabHandle(tab_id).Get();
            const std::optional<PeekState> peek =
                tab ? ui->PeekStateOf(tab->GetContents()) : std::nullopt;
            return peek ? peek->peek->GetContents() : nullptr;
          },
          base::Unretained(this)),
      base::BindRepeating([](WindowUI* ui) { ui->overlay_->RedrawCards(); },
                          base::Unretained(this)));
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
  UpdateAddressBar();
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
  // Though its window isn't the active one.
  SetSwipePages();
  overlay_->BeginSwipe(back);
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
    // Before the page has come, which may take longer than the next swipe.
    ReadyHistorySwipe();
  }
}

void WindowUI::ReadyHistorySwipe() {
  if (contents_ && (IsActive() || WindowWithSwipePages() == this)) {
    SetSwipePages();
  }
}

// static
WindowUI* WindowUI::WindowWithSwipePages(WindowUI* next) {
  static base::NoDestructor<base::WeakPtr<WindowUI>> window;
  WindowUI* const last = window->get();
  if (next) {
    *window = next->weak_factory_.GetWeakPtr();
  }
  return last;
}

void WindowUI::SetSwipePages() {
  if (WindowUI* last = WindowWithSwipePages(this);
      last && last != this && last->overlay_) {
    last->overlay_->SetSwipePages(nullptr, nullptr);
  }
  overlay_->SetSwipePages(PageSnapshotAtOffset(contents_, -1),
                          PageSnapshotAtOffset(contents_, 1));
}

void WindowUI::WillNavigate(content::WebContents* contents) {
  // The page being left, for a swipe back or forward to it.
  CapturePageSnapshot(contents, base::BindOnce(&WindowUI::ReadyHistorySwipe,
                                               weak_factory_.GetWeakPtr()));
}

void WindowUI::DidNavigate() {
  ReadyHistorySwipe();
}

void WindowUI::DidActivate() {
  ReadyHistorySwipe();
}

void WindowUI::SetContents(content::WebContents* contents) {
  const bool changed = contents != contents_;
  if (changed) {
    if (contents_) {
      // As the user last saw it.
      TakePicture(GetCardContents());
    }
    if (!contents) {
      drawing_pages_.clear();
    }
    if (IsCardPage(contents)) {
      SetCardPage(nullptr);
    }
    // Both are on show as the window goes through the tabs used lately.
    if (contents_ && contents && contents != GetCardContents() &&
        overlay_->HoldsTabs() && overlay_->StepsBack()) {
      SetCardPage(GetCardContents());
      if (tabs::TabInterface* left =
              tabs::TabInterface::MaybeGetFromContents(card_page_.get())) {
        overlay_->KeepPage(left->GetHandle().raw_value());
      }
    }
    swiped_ = nullptr;
    swipe_navigation_.reset();
    overlay_->EndSwipe();
    KeepLeftPages(contents);
  }
  contents_ = contents;
  if (changed) {
    ReadyHistorySwipe();
  }
  if (std::optional<PeekState> peek = PeekStateOf(contents)) {
    // Or its page would be as large as the window until SetPeeks().
    peek_ = peek;
  }
  PlacePages();
  if (changed && contents && overlay_->StepsBack()) {
    TellWhenDrawn(contents);
  }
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
  if (split_ && (IsCardPage(split_->left->GetContents()) ||
                 IsCardPage(split_->right->GetContents()))) {
    // The one the user rested on, which is on the active tab's card now.
    SetCardPage(nullptr);
  }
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
  if (devtools) {
    retiring_page_ = nullptr;
    DropLeftPages();
  }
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

  std::vector<std::pair<tabs::TabHandle, tabs::TabHandle>> handles;
  for (const PeekState& peek : peeks) {
    handles.emplace_back(peek.lower->GetHandle(), peek.peek->GetHandle());
  }
  const auto before = std::exchange(peek_pairs_, std::move(handles));
  auto refresh = [this](const auto& pairs, const auto& but) {
    for (const auto& pair : pairs) {
      if (!std::ranges::contains(but, pair)) {
        pictures_->Refresh(pair.first.raw_value());
      }
    }
  };
  refresh(before, peek_pairs_);
  refresh(peek_pairs_, before);
  if (card_page_) {
    SetCardPage(card_page_.get());
  }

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
  if (card && !peek_ && devtools_) {
    // DevTools have docked as it grew into a tab, and its page would be
    // stretched over them.
    card = nullptr;
    cover = 0;
  }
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

bool WindowUI::MovesPages() const {
  // What covers them has them out of sight, but for the omnibar, which opens
  // over a page the user is going to.
  const bool is_covered = overlay_->IsCovered() && !overlay_->ShowsOmnibar();
  // And stepping back from them moves them already.
  return overlay_->ui() && IsVisible() && shows_controls_ && !devtools_ &&
         !is_covered && !overlay_->StepsBack() &&
         !gfx::Animation::PrefersReducedMotion();
}

void WindowUI::KeepLeftPages(content::WebContents* next) {
  for (const LeftPage& page : std::exchange(left_pages_, {})) {
    // It may be what the window goes back to, without the peek it was under.
    GetPages().Cover(page.contents.get(), 0);
  }
  came_pages_.clear();
  overlay_->StopColumn();
  // With none, the last one is going from the window.
  if (!next || !contents_ || !MovesPages()) {
    return;
  }
  for (const PagesView::Page& page : GetShownPages()) {
    left_pages_.push_back({page.contents->GetWeakPtr(), page.place});
  }
  left_pages_wait_ = true;
  base::SequencedTaskRunner::GetCurrentDefault()->PostTask(
      FROM_HERE, base::BindOnce(
                     [](base::WeakPtr<WindowUI> ui) {
                       if (ui && ui->left_pages_wait_) {
                         ui->DropLeftPages();
                       }
                     },
                     weak_factory_.GetWeakPtr()));
}

void WindowUI::DropLeftPages() {
  left_pages_wait_ = false;
  came_pages_.clear();
  overlay_->StopColumn();
  if (!std::exchange(left_pages_, {}).empty()) {
    PlacePages();
  }
}

void WindowUI::ForgetPage(content::WebContents* contents) {
  auto is_it = [contents](const LeftPage& page) {
    return page.contents.get() == contents;
  };
  const bool was_card = IsCardPage(contents);
  if (was_card) {
    SetCardPage(nullptr);
  }
  const bool was_drawing = std::erase_if(
      drawing_pages_,
      [contents](const auto& page) { return page.get() == contents; });
  if (std::erase_if(left_pages_, is_it) || was_card || was_drawing) {
    PlacePages();
  }
}

void WindowUI::TellWhenDrawn(content::WebContents* contents) {
  std::vector<content::WebContents*> pages = {contents};
  if (const std::optional<PeekState> peek = PeekStateOf(contents)) {
    pages = {peek->lower->GetContents(), peek->peek->GetContents()};
  }
  tabs::TabInterface* tab =
      tabs::TabInterface::MaybeGetFromContents(pages.front());
  if (!tab) {
    return;
  }
  const base::RepeatingClosure drawn = base::BarrierClosure(
      pages.size(),
      base::BindOnce(&UiOverlay::SetPageDrawn, overlay_->GetWeakPtr(),
                     tab->GetHandle().raw_value()));
  for (content::WebContents* page : pages) {
    WhenPageDraws(page, drawn);
  }
}

std::optional<PeekState> WindowUI::PeekStateOf(
    content::WebContents* contents) const {
  for (const auto& [lower, peek] : peek_pairs_) {
    tabs::TabInterface* under = lower.Get();
    tabs::TabInterface* over = peek.Get();
    if (contents && under && over &&
        (under->GetContents() == contents || over->GetContents() == contents)) {
      return PeekState{under, over, contents == contents_};
    }
  }
  return std::nullopt;
}

bool WindowUI::IsPeek(content::WebContents* contents) const {
  const std::optional<PeekState> peek = PeekStateOf(contents);
  return peek && peek->peek->GetContents() == contents;
}

void WindowUI::PutOutOfSight(content::WebContents* contents) {
  // Out of the window rather than clear, which Chromium has no page be.
  const gfx::Rect bounds = GetPages().BoundsOf(contents);
  const FiberUiPanel below = {
      .x = static_cast<float>(bounds.x()),
      .y = static_cast<float>(2 * GetPages().GetSize().height()),
      .width = static_cast<float>(bounds.width()),
      .height = static_cast<float>(bounds.height()),
      .opacity = 1};
  GetPages().Transform(contents, &below);
}

void WindowUI::PlaceAsPartOf(const gfx::Rect& from,
                             const FiberUiPanel& to,
                             content::WebContents* contents) {
  const gfx::Rect bounds = GetPages().BoundsOf(contents);
  const float scale = to.width / std::max(from.width(), 1);
  const float own_radius = GetPages().RadiusOf(contents) * scale;
  const FiberUiPanel card = {
      .x = to.x + (bounds.x() - from.x()) * scale,
      .y = to.y + (bounds.y() - from.y()) * scale,
      .width = bounds.width() * scale,
      .height = bounds.height() * scale,
      // Those of a split are round where they belong too, and would be square
      // just before they're there. A peek's isn't at the corners of the rest.
      .radius = IsPeek(contents) ? own_radius : std::max(to.radius, own_radius),
      .opacity = to.opacity,
  };
  GetPages().Transform(contents, &card);
  GetPages().Round(contents, &card.radius);
}

void WindowUI::PlaceBack(const FiberUiPanel* active,
                         const FiberUiPanel* shown,
                         const FiberUiPanel* split) {
  std::vector<PagesView::Page> pages = GetShownPages();
  if (contents_ && devtools_) {
    pages.push_back({devtools_.get(), PagesView::Page::Place::kDevTools});
  }
  auto place = [this](content::WebContents* contents,
                      const FiberUiPanel* window) {
    if (!window) {
      GetPages().Transform(contents, nullptr);
      GetPages().Round(contents, nullptr);
      return;
    }
    if (!window->opacity) {
      PutOutOfSight(contents);
      return;
    }
    PlaceAsPartOf(gfx::Rect(GetPages().GetSize()), *window, contents);
  };
  // With its DevTools, if it has them.
  const bool is_right_active =
      ShowsSplit() && split_->right->GetContents() == contents_;
  for (const PagesView::Page& page : pages) {
    if (page.place == PagesView::Page::Place::kRight ||
        (page.place == PagesView::Page::Place::kDevTools && is_right_active)) {
      place(page.contents, split);
      continue;
    }
    // A peek's page goes with its own card, which is drawn on this one, once
    // the UI has heard of it.
    if (page.place != PagesView::Page::Place::kPeek || !active ||
        !active->opacity || !peek_tab_) {
      place(page.contents, active);
    }
  }
  for (content::WebContents* page : {card_page_.get(), card_peek_.get()}) {
    if (page &&
        !std::ranges::contains(pages, page, &PagesView::Page::contents)) {
      place(page, shown);
    }
  }
  if (!active) {
    backdrop_tab_ = 0;
    GetPages().SetBackdrop(SkBitmap());
    LeaveCardPage();
  }
}

void WindowUI::ShowPageOf(int32_t tab_id) {
  LeaveCardPage();
  tabs::TabInterface* tab = tabs::TabHandle(tab_id).Get();
  content::WebContents* contents = tab ? tab->GetContents() : nullptr;
  if (!contents || contents == contents_) {
    return;
  }
  FrameLog::Other other(overlay_->frame_log(), "pages shown");
  SetCardPage(contents);
  for (content::WebContents* page : {card_page_.get(), card_peek_.get()}) {
    if (page) {
      // One from an earlier session, say, is why the user would wait on it.
      WillOnlyShow(page);
      page->GetController().LoadIfNecessary();
    }
  }
  PlacePages();
  TellWhenDrawn(contents);
  LookAnew(contents);
}

void WindowUI::DidChangeTab(content::WebContents* contents) {
  if (overlay_->StepsBack() &&
      (contents == GetCardContents() || IsCardPage(contents))) {
    LookAnew(contents);
  }
}

void WindowUI::LookAnew(content::WebContents* contents) {
  looks_anew_.Start(FROM_HERE, kLookDelay,
                    base::BindOnce(
                        [](base::WeakPtr<WindowUI> ui,
                           base::WeakPtr<content::WebContents> contents) {
                          // One that was left had its picture taken then.
                          if (ui && contents && ui->overlay_->StepsBack() &&
                              (contents.get() == ui->GetCardContents() ||
                               ui->IsCardPage(contents.get()))) {
                            ui->TakePicture(contents.get());
                          }
                        },
                        weak_factory_.GetWeakPtr(), contents->GetWeakPtr()));
}

void WindowUI::SetCardPage(content::WebContents* contents) {
  const std::optional<PeekState> peek = PeekStateOf(contents);
  content::WebContents* page = peek ? peek->lower->GetContents() : contents;
  card_page_ = page ? page->GetWeakPtr() : nullptr;
  card_peek_ = peek ? peek->peek->GetContents()->GetWeakPtr() : nullptr;
}

void WindowUI::LeaveCardPage() {
  if (content::WebContents* contents = card_page_.get()) {
    TakePicture(contents);
    GetPages().Cover(contents, 0);
    SetCardPage(nullptr);
    PlacePages();
  }
}

void WindowUI::TakePicture(content::WebContents* contents) {
  if (const std::optional<PeekState> peek = PeekStateOf(contents)) {
    TakePictureOfOnly(peek->lower->GetContents());
    TakePictureOfOnly(peek->peek->GetContents());
  } else {
    TakePictureOfOnly(contents);
  }
}

void WindowUI::TakePictureOfOnly(content::WebContents* contents) {
  tabs::TabInterface* tab = tabs::TabInterface::MaybeGetFromContents(contents);
  if (!tab) {
    return;
  }
  const base::WeakPtr<content::WebContents> page = contents->GetWeakPtr();
  std::erase_if(drawing_pages_, [contents](const auto& page) {
    return !page || page.get() == contents;
  });
  drawing_pages_.push_back(page);
  if (drawing_pages_.size() > kMostDrawingPages) {
    drawing_pages_.erase(drawing_pages_.begin());
  }
  TakePagePicture(
      contents, overlay_->GetCardScale(),
      base::BindOnce(&WindowUI::DidTakePicture, weak_factory_.GetWeakPtr(),
                     page, tab->GetHandle().raw_value()));
}

void WindowUI::DidTakePicture(base::WeakPtr<content::WebContents> page,
                              int32_t tab_id) {
  if (std::erase_if(drawing_pages_, [&page](const auto& drawing) {
        return !drawing || drawing.get() == page.get();
      })) {
    PlacePages();
  }
  // Whose card it's on.
  const std::optional<PeekState> peek = PeekStateOf(page.get());
  pictures_->Refresh(peek ? peek->lower->GetHandle().raw_value() : tab_id);
  // There's room for another.
  FreshenPictures();
  if (backdrop_tab_ != tab_id) {
    RenewBackdrop(tab_id);
    return;
  }
  // The one it has is hardly different, and all the glass is drawn again for as
  // long as it fades to another.
  renews_backdrop_.Start(
      FROM_HERE, kStepTime,
      base::BindOnce(&WindowUI::RenewBackdrop, base::Unretained(this), tab_id));
}

void WindowUI::RenewBackdrop(int32_t tab_id) {
  if (overlay_->StepsBack() && overlay_->BackdropTab() == tab_id) {
    SetBackdropOf(tab_id);
  }
}

void WindowUI::SetNearTabs(base::span<const int32_t> tabs,
                           base::span<const int32_t> in_sight) {
  pictures_->SetNear(tabs);
  if (std::ranges::equal(in_sight, in_sight_) &&
      freshened_at_ == GetPages().GetPageSize()) {
    return;
  }
  in_sight_.assign(in_sight.begin(), in_sight.end());
  if (in_sight_.empty()) {
    freshens_.Stop();
    freshened_.clear();
  } else {
    freshens_.Start(FROM_HERE, kFreshenDelay, this, &WindowUI::FreshenPictures);
  }
}

void WindowUI::FreshenPictures() {
  const gfx::Size size = GetPages().GetPageSize();
  if (std::exchange(freshened_at_, size) != size) {
    freshened_.clear();
  }
  const std::vector<PagesView::Page> shown = GetShownPages();
  std::vector<content::WebContents*> stale;
  auto freshen = [&](tabs::TabInterface* tab, const gfx::Size& now) {
    content::WebContents* contents = tab ? tab->GetContents() : nullptr;
    const gfx::Size pictured = GetPicturedSize(contents);
    if (pictured.IsEmpty() || pictured == now || contents->IsCrashed() ||
        contents->GetController().NeedsReload() || IsCardPage(contents) ||
        std::ranges::contains(shown, contents, &PagesView::Page::contents) ||
        drawing_pages_.size() == kMostDrawingPages ||
        !freshened_.insert(tab->GetHandle().raw_value()).second) {
      return;
    }
    WillOnlyShow(contents);
    drawing_pages_.push_back(contents->GetWeakPtr());
    stale.push_back(contents);
  };
  for (int32_t id : in_sight_) {
    tabs::TabInterface* tab = tabs::TabHandle(id).Get();
    freshen(tab, size);
    if (const std::optional<PeekState> peek =
            PeekStateOf(tab ? tab->GetContents() : nullptr)) {
      freshen(peek->peek, GetPeekBounds(size).size());
    }
  }
  if (stale.empty()) {
    return;
  }
  FrameLog::Other other(overlay_->frame_log(), "pages freshened");
  PlacePages();
  for (content::WebContents* contents : stale) {
    WhenPageDraws(contents,
                  base::BindOnce(
                      [](base::WeakPtr<WindowUI> ui,
                         base::WeakPtr<content::WebContents> contents) {
                        if (ui && contents) {
                          ui->TakePictureOfOnly(contents.get());
                        }
                      },
                      weak_factory_.GetWeakPtr(), contents->GetWeakPtr()));
  }
}

void WindowUI::ShowCards(base::span<const FiberUiCard> cards) {
  const gfx::Size size = GetPages().GetPageSize();
  std::vector<PagesView::Card> shown;
  for (const FiberUiCard& card : cards) {
    scoped_refptr<CardPicture> look;
    if (card.picture > 0) {
      const std::string_view key(card.key);
      look = key == "closed" ? closed_picture_ : pictures_->Get(card.tab, size);
      if (key != "closed" && (!look || pictures_->IsSaved(card.tab))) {
        FrameLog::Other other(overlay_->frame_log(), "faces");
        const auto [title, icon] = overlay_->GetFace(card);
        look = pictures_->GetFace(
            std::string(base::RemovePrefix(key, "dropped-").value_or(key)),
            title, icon, size.width(), overlay_->surface().GetScale(),
            std::move(look));
      }
    }
    shown.push_back({card.key, card.place, card.picture, card.dimming,
                     card.edge, card.shadow, card.behind, std::move(look)});
  }
  GetPages().ShowCards(shown);
  if (cards.empty()) {
    closed_picture_ = nullptr;
  }
}

void WindowUI::SetBackdropOf(int32_t tab_id) {
  tabs::TabInterface* tab = tabs::TabHandle(tab_id).Get();
  content::WebContents* contents = tab ? tab->GetContents() : nullptr;
  const SkBitmap backdrop = GetPageBackdrop(contents);
  const bool is_drawing = std::ranges::any_of(
      drawing_pages_,
      [contents](const auto& page) { return contents == page.get(); });
  if (!backdrop.drawsNothing()) {
    backdrop_tab_ = tab_id;
    GetPages().SetBackdrop(backdrop);
  } else if (!contents || !is_drawing) {
    // Or it would be the color of another page. One that's drawing has its own
    // soon.
    backdrop_tab_ = 0;
    GetPages().SetBackdrop(GetPlainBackdrop());
  }
}

void WindowUI::WillClosePage(content::WebContents* contents,
                             scoped_refptr<CardPicture> picture) {
  closed_picture_ = contents == contents_ ? std::move(picture) : nullptr;
}

void WindowUI::DidGoToPage(const ColumnMove& move, int32_t from) {
  overlay_->SetNewTabFrom(from);
  const bool was_closed =
      move.how == FIBER_UI_CLOSED_PAGE || move.how == FIBER_UI_DROPPED_NEW_TAB;
  if (!was_closed) {
    // The user chose to stay on the page it's of.
    closed_picture_ = nullptr;
  }
  if (!contents_ || !MovesPages() || (!was_closed && left_pages_.empty())) {
    DropLeftPages();
    return;
  }
  left_pages_wait_ = false;
  if (was_closed) {
    // It's gone, and was all there was to see go.
    left_pages_.clear();
    PlacePages();
  }
  came_pages_.clear();
  came_to_ = gfx::Rect();
  for (const PagesView::Page& page : GetShownPages()) {
    // The side of a split that stays.
    const bool stays =
        std::ranges::any_of(left_pages_, [&](const LeftPage& left) {
          return left.contents.get() == page.contents;
        });
    if (!stays &&
        !(was_closed && page.place == PagesView::Page::Place::kRight)) {
      came_pages_.push_back(page.contents->GetWeakPtr());
      came_to_.Union(GetPages().BoundsOf(page.contents));
    }
  }
  // Or it would go with the others.
  std::erase_if(left_pages_, [shown = GetShownPages()](const LeftPage& left) {
    return std::ranges::contains(shown, left.contents.get(),
                                 &PagesView::Page::contents);
  });
  overlay_->MoveColumn(move, came_to_);
}

void WindowUI::PlaceColumn(const FiberUiPanel* front,
                           const FiberUiPanel* left) {
  if (!front) {
    for (const auto& contents : std::exchange(came_pages_, {})) {
      // The peek's own card has it.
      if (contents &&
          !(peek_ && peek_->peek->GetContents() == contents.get())) {
        GetPages().Transform(contents.get(), nullptr);
        GetPages().Round(contents.get(), nullptr);
      }
    }
    if (!std::exchange(left_pages_, {}).empty()) {
      PlacePages();
    }
    return;
  }
  auto place = [this](content::WebContents* contents,
                      const FiberUiPanel& area) {
    if (!came_to_.IsEmpty()) {
      PlaceAsPartOf(came_to_, area, contents);
    }
  };
  for (const auto& contents : came_pages_) {
    if (contents && !(peek_ && peek_->peek->GetContents() == contents.get())) {
      place(contents.get(), *front);
    }
  }
  if (!left) {
    return;
  }
  for (const LeftPage& page : left_pages_) {
    if (page.contents) {
      place(page.contents.get(), *left);
    }
  }
}

std::vector<PagesView::Page> WindowUI::GetShownPages() const {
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
  }
  return pages;
}

content::WebContents* WindowUI::GetCardContents() const {
  return ShowsSplit() ? split_->left->GetContents() : contents_.get();
}

void WindowUI::PlacePages() {
  std::vector<PagesView::Page> pages = GetShownPages();
  if (contents_ && devtools_) {
    pages.push_back({devtools_.get(), PagesView::Page::Place::kDevTools});
  }
  for (const LeftPage& page : left_pages_) {
    content::WebContents* contents = page.contents.get();
    if (contents &&
        !std::ranges::contains(pages, contents, &PagesView::Page::contents)) {
      pages.push_back({contents, page.place, /*leaves=*/true});
    }
  }
  // Each as large as it would be with its tab active.
  auto add = [&](content::WebContents* page) {
    if (page &&
        !std::ranges::contains(pages, page, &PagesView::Page::contents)) {
      pages.push_back({page, IsPeek(page) ? PagesView::Page::Place::kPeek
                                          : PagesView::Page::Place::kFront});
    }
  };
  if (!GetPages().BoundsOf(contents_).IsEmpty()) {
    // Until SetSplit() and SetPeeks(), those may be the last tab's. Out of the
    // window for even that long, a page has to draw anew, and flashes.
    add(contents_);
  }
  add(card_page_.get());
  add(card_peek_.get());
  for (const auto& page : drawing_pages_) {
    if (contents_) {
      add(page.get());
    }
  }
  GetPages().SetTop(shows_controls_ ? address_bar_height() : 0);
  GetPages().SetPages(pages, split_ ? split_->ratio : 0.5,
                      devtools_ ? contents_.get() : nullptr,
                      devtools_strategy_);
  // WebView makes the widget each page's source as it takes it.
  for (const PagesView::Page& page : pages) {
    page.contents->SetColorProviderSource(window_);
  }
  if (card_page_) {
    GetPages().Cover(card_page_.get(), card_peek_ ? 1 : 0);
  }
  overlay_->StackAtTop();
  OnPagesPlaced();
}

void WindowUI::OnPagesPlaced() {
  if (overlay_) {
    const bool in_peek = ShowsPeek() && peek_->peek->GetContents() == contents_;
    overlay_->SetPage(GetPages().BoundsOf(contents_),
                      in_peek ? kPeekCornerRadius : 0);
    SendSplit();
    const bool has_peek = peek_tab_ && ShowsPeek();
    if (has_peek &&
        GetPages().BoundsOf(peek_->peek->GetContents()) != peek_bounds_) {
      SendPeek(FIBER_UI_AT_ONCE);
    } else if (has_peek || retiring_page_) {
      overlay_->PlacePeek();
    }
    // Placing them has put them where they belong.
    const std::vector<PagesView::Page> shown = GetShownPages();
    for (const auto& page : drawing_pages_) {
      auto is_it = [&page](const auto& other) {
        return other.contents.get() == page.get();
      };
      if (page && !IsCardPage(page.get()) &&
          std::ranges::none_of(shown, is_it) &&
          std::ranges::none_of(left_pages_, is_it)) {
        PutOutOfSight(page.get());
      }
    }
    if (!came_pages_.empty()) {
      overlay_->PlaceColumn();
    }
    if (overlay_->StepsBack()) {
      overlay_->PlaceCards();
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

int WindowUI::address_bar_height() const {
  return HasAddressBar(window_->browser()) ? GetAddressBarHeight() : 0;
}

void WindowUI::UpdateAddressBar() {
  if (HasAddressBar(window_->browser())) {
    AddressBar bar = GetAddressBar(window_->browser());
    bar.height = GetAddressBarHeight();
    bar.start = GetAddressBarStart();
    overlay_->SetAddressBar(bar);
  }
}

void WindowUI::SetPageState(const PageState& state) {
  UpdateTitle();
  UpdateAddressBar();
  const bool incognito = window_->browser()->GetProfile()->IsOffTheRecord();
  overlay_->SetIncognito(incognito);
  has_passthrough_ = state.key_passthrough;
  overlay_->ShowPassthrough(has_passthrough_ && shows_controls_);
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
    // For the window to land on its card.
    overlay_->SendTabs();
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
    case FIBER_UI_LEAVE_NEW_TAB:
      overlay_->Close();
      window_->LeaveNewTab();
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

void WindowUI::SwitchThroughRecent(const std::vector<int32_t>& recent, int by) {
  if (overlay_->HoldsTabs()) {
    overlay_->StepHeldTabs(by);
    return;
  }
  const int count = static_cast<int>(recent.size());
  const int32_t next = recent[((by % count) + count) % count];
  if (!overlay_->IsControlDown()) {
    // Picked in a menu, or let go of before a busy page passed the keys on.
    window_->SelectTab(next);
    return;
  }
  const bool were_open = overlay_->ShowsTabs();
  overlay_->HoldTabs(recent, by);
  if (!were_open) {
    // At once, so that a tap of the keys is all it takes.
    if (tabs::TabInterface* tab = tabs::TabHandle(next).Get()) {
      WillOnlyShow(tab->GetContents());
    }
    window_->SelectTab(next);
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

bool WindowUI::DropNewTab() {
  return window_->DropNewTab();
}

void WindowUI::DidHideTabs() {
  // Later, once the window has gone to the tab they closed for.
  base::SequencedTaskRunner::GetCurrentDefault()->PostTask(
      FROM_HERE, base::BindOnce(&FiberBrowserWindow::DidSettleOnTab,
                                window_->GetWeakPtr()));
}

void WindowUI::DidShowTabs() {
  if (overlay_->StepsBack()) {
    DropLeftPages();
  }
  // A split's right one too, which has a card of its own if they're separated.
  for (const PagesView::Page& page : GetShownPages()) {
    TakePictureOfOnly(page.contents);
  }
  overlay_->TellNearTabs();
  FreshenPictures();
  if (downloads_) {
    downloads_->OnShown();
  }
}

}  // namespace fiber
