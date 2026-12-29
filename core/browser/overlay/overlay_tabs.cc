#include "fiber/browser/overlay/overlay_tabs.h"

#include <algorithm>
#include <utility>

#include "base/numerics/safe_conversions.h"
#include "base/strings/utf_string_conversions.h"
#include "fiber/browser/overlay/downloads_data.h"
#include "fiber/browser/overlay/tabs_data.h"
#include "fiber/browser/overlay/ui_library.h"
#include "fiber/browser/overlay/ui_pixels.h"
#include "fiber/frontend/fiber_ui.h"

namespace fiber {

namespace {

// Pins or a shelf's pages, and what they point to.
struct PinsData {
  PinsData(const std::vector<PinState>& states, float scale);
  PinsData(PinsData&&) = default;

  struct Strings {
    std::string title;
    std::string url;
    UiPixels favicon;
  };

  std::vector<Strings> strings;
  std::vector<FiberUiPin> pins;
};

PinsData::PinsData(const std::vector<PinState>& states, float scale)
    : strings(states.size()) {
  for (size_t i = 0; i < states.size(); ++i) {
    const PinState& state = states[i];
    strings[i] = {
        .title = base::UTF16ToUTF8(state.title),
        .url = base::UTF16ToUTF8(state.url),
        .favicon = CopyPixels(state.favicon, scale),
    };
    pins.push_back({
        .id = state.id.c_str(),
        .title = strings[i].title.c_str(),
        .url = strings[i].url.c_str(),
        .favicon = strings[i].favicon.bgra.data(),
        .favicon_size = strings[i].favicon.size,
        .tab = state.tab.raw_value(),
        .loading = state.loading,
        .at_pinned_url = state.at_pinned_url,
    });
  }
}

}  // namespace

OverlayTabs::OverlayTabs() = default;

OverlayTabs::~OverlayTabs() = default;

void OverlayTabs::SetTabs(std::vector<TabState> tabs, int32_t active) {
  tabs_ = std::move(tabs);
  active_ = active;
  changed_ = true;
}

void OverlayTabs::SetSplit(int32_t left, int32_t right) {
  changed_ |= left != split_left_ || right != split_right_;
  split_left_ = left;
  split_right_ = right;
}

void OverlayTabs::SetPeeks(std::vector<std::pair<int32_t, int32_t>> peeks) {
  changed_ |= peeks != peeks_;
  peeks_ = std::move(peeks);
}

void OverlayTabs::SetPins(const std::vector<PinState>& pins,
                          const std::vector<ShelfState>& shelves) {
  pins_ = pins;
  shelves_ = shelves;
  changed_ = true;
}

void OverlayTabs::SetAddress(const std::u16string& address, bool incognito) {
  address_ = address;
  incognito_ = incognito;
  changed_ = true;
}

void OverlayTabs::SetDownloads(std::vector<DownloadState> downloads) {
  downloads_ = std::move(downloads);
  downloads_changed_ = true;
}

bool OverlayTabs::Has(int32_t tab) const {
  return std::ranges::contains(tabs_, tab, &TabState::id);
}

std::pair<std::u16string, gfx::Image> OverlayTabs::GetFace(std::string_view key,
                                                           int32_t tab) const {
  if (auto it = std::ranges::find(tabs_, tab, &TabState::id);
      it != tabs_.end()) {
    return {it->title, it->favicon};
  }
  auto find = [key](const std::vector<PinState>& pins) {
    return std::ranges::find_if(
        pins, [key](const PinState& pin) { return key.ends_with(pin.id); });
  };
  if (auto it = find(pins_); it != pins_.end()) {
    return {it->title, it->favicon};
  }
  for (const ShelfState& shelf : shelves_.value_or(std::vector<ShelfState>())) {
    if (auto it = find(shelf.pages); it != shelf.pages.end()) {
      return {it->title, it->favicon};
    }
  }
  return {};
}

void OverlayTabs::SendTo(FiberUi* ui, float scale) {
  static_assert(tabs::TabHandle::NullValue == 0);
  SendDownloadsTo(ui, scale);
  if (!std::exchange(changed_, false)) {
    return;
  }
  const PinsData pins(pins_, scale);
  Lib()->fiber_ui_set_pins(ui, pins.pins.data(), pins.pins.size());
  if (shelves_) {
    std::vector<std::string> names;
    std::vector<PinsData> pages;
    std::vector<FiberUiShelf> shelves;
    names.reserve(shelves_->size());
    for (const ShelfState& shelf : *shelves_) {
      names.push_back(base::UTF16ToUTF8(shelf.name));
      pages.emplace_back(shelf.pages, scale);
      shelves.push_back({
          .id = shelf.id.c_str(),
          .name = names.back().c_str(),
          .pages = pages.back().pins.data(),
          .page_count = pages.back().pins.size(),
      });
    }
    Lib()->fiber_ui_set_shelves(ui, shelves.data(), shelves.size());
  }
  const TabsData tabs(tabs_, scale);
  Lib()->fiber_ui_set_split(ui, split_left_, split_right_);
  std::vector<FiberUiPeek> peeks;
  for (const auto& [lower, peek] : peeks_) {
    peeks.push_back({.lower = lower, .peek = peek});
  }
  Lib()->fiber_ui_set_peeks(ui, peeks.data(), peeks.size());
  Lib()->fiber_ui_set_tabs(ui, tabs.tabs().data(), tabs.tabs().size(), active_);
  Lib()->fiber_ui_set_address(ui, base::UTF16ToUTF8(address_).c_str(),
                              incognito_);
}

void OverlayTabs::SendDownloadsTo(FiberUi* ui, float scale) {
  if (!std::exchange(downloads_changed_, false)) {
    return;
  }
  const DownloadsData data(downloads_, scale);
  Lib()->fiber_ui_set_downloads(ui, data.downloads().data(),
                                data.downloads().size());
}

}  // namespace fiber
