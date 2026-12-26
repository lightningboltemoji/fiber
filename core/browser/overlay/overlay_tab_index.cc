#include "fiber/browser/overlay/overlay_tab_index.h"

#include <deque>
#include <string>
#include <utility>

#include "base/i18n/time_formatting.h"
#include "base/numerics/clamped_math.h"
#include "base/strings/strcat.h"
#include "base/strings/utf_string_conversions.h"
#include "fiber/browser/overlay/tabs_data.h"
#include "fiber/browser/overlay/ui_library.h"
#include "fiber/browser/overlay/ui_overlay.h"
#include "fiber/browser/window/tab_state.h"

namespace fiber {

namespace {

// As in "Yesterday at 6:40 PM".
std::string DateAndTime(base::Time date) {
  const int days = base::ClampRound(
      (base::Time::Now().LocalMidnight() - date.LocalMidnight()) /
      base::Days(1));
  const std::u16string day = days == 0   ? u"Today"
                             : days == 1 ? u"Yesterday"
                                         : base::TimeFormatShortDate(date);
  return base::UTF16ToUTF8(
      base::StrCat({day, u" at ", base::TimeFormatTimeOfDay(date)}));
}

}  // namespace

namespace {

// Of the favicons, for whichever window shows them.
constexpr float kScale = 2;

}  // namespace

// static
std::unique_ptr<TabIndex> TabIndex::Create() {
  return std::make_unique<OverlayTabIndex>();
}

OverlayTabIndex::OverlayTabIndex()
    : index_(Lib() ? Lib()->fiber_index_new() : nullptr) {}

OverlayTabIndex::~OverlayTabIndex() {
  if (index_) {
    Lib()->fiber_index_free(index_.ExtractAsDangling());
  }
}

void OverlayTabIndex::AddOverlay(base::WeakPtr<UiOverlay> overlay) {
  std::erase_if(overlays_, [](const auto& known) { return !known; });
  overlays_.push_back(std::move(overlay));
}

void OverlayTabIndex::SendTo(FiberUi* ui) {
  if (index_) {
    Lib()->fiber_ui_set_index(ui, index_);
  }
}

void OverlayTabIndex::SetTabs(const std::vector<tabs::TabInterface*>& tabs) {
  if (!index_) {
    return;
  }
  std::vector<TabState> states;
  for (tabs::TabInterface* tab : tabs) {
    states.push_back(TabStateFor(tab));
  }
  const TabsData data(states, kScale);
  Lib()->fiber_index_set_tabs(index_, data.tabs().data(), data.tabs().size());
  DidChange(/*is_text=*/false);
}

void OverlayTabIndex::SetPageText(int32_t tab_id, const std::string& text) {
  if (index_) {
    Lib()->fiber_index_set_page_text(index_, tab_id, text.c_str());
    DidChange(/*is_text=*/true);
  }
}

void OverlayTabIndex::SetRestorables(
    const std::vector<Restorable>& restorables) {
  if (!index_) {
    return;
  }
  // What the lists point to.
  std::vector<std::vector<std::pair<std::string, std::string>>> strings;
  std::vector<std::vector<FiberUiPage>> pages;
  std::vector<FiberUiRestorable> list;
  std::deque<std::string> dates;
  for (const Restorable& restorable : restorables) {
    auto& names = strings.emplace_back();
    for (const Restorable::Page& page : restorable.pages) {
      names.emplace_back(base::UTF16ToUTF8(page.title),
                         base::UTF16ToUTF8(page.url));
    }
    auto& listed = pages.emplace_back();
    for (const auto& [title, url] : names) {
      listed.push_back({.title = title.c_str(), .url = url.c_str()});
    }
    list.push_back({
        .id = restorable.id.c_str(),
        .session = restorable.kind == Restorable::Kind::kSession,
        .date = restorable.date.InSecondsFSinceUnixEpoch(),
        .when = dates.emplace_back(DateAndTime(restorable.date)).c_str(),
        .window_count = restorable.window_count,
        .pages = listed.data(),
        .page_count = listed.size(),
    });
  }
  Lib()->fiber_index_set_restorables(index_, list.data(), list.size());
  DidChange(/*is_text=*/false);
}

void OverlayTabIndex::DidChange(bool is_text) {
  for (const base::WeakPtr<UiOverlay>& overlay : overlays_) {
    if (overlay) {
      overlay->TabIndexChanged(is_text);
    }
  }
}

}  // namespace fiber
