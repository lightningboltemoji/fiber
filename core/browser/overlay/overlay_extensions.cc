#include "fiber/browser/overlay/overlay_extensions.h"

#include <optional>
#include <utility>

#include "base/functional/bind.h"
#include "base/strings/utf_string_conversions.h"
#include "content/public/browser/web_contents.h"
#include "fiber/browser/context_menu/menu_items.h"
#include "fiber/browser/extensions/fiber_extensions_toolbar.h"
#include "fiber/browser/overlay/ui_library.h"
#include "fiber/browser/overlay/ui_overlay.h"
#include "fiber/browser/overlay/ui_pixels.h"
#include "ui/base/models/menu_model.h"
#include "ui/events/event_constants.h"

namespace fiber {

namespace {

// 0 for a transparent one, which means the default.
uint32_t ToRgba(SkColor color) {
  return SkColorGetA(color) == SK_AlphaTRANSPARENT
             ? 0
             : (SkColorGetR(color) << 24 | SkColorGetG(color) << 16 |
                SkColorGetB(color) << 8 | SkColorGetA(color));
}

struct ExtensionData {
  std::string name;
  std::string tooltip;
  std::string badge;
  UiPixels icon;
};

}  // namespace

OverlayPopup::OverlayPopup(base::WeakPtr<UiOverlay> overlay,
                           const std::string& extension_id,
                           gfx::NativeView page,
                           base::OnceClosure closed)
    : OverlayPage(std::move(overlay)),
      extension_id_(extension_id),
      page_(page),
      closed_(std::move(closed)) {
  this->overlay()->SetPopup(this);
}

OverlayPopup::~OverlayPopup() {
  if (!overlay()) {
    return;
  }
  SetPage(gfx::NativeView());
  if (overlay()->ui()) {
    Lib()->fiber_ui_set_popup(overlay()->ui(), nullptr, 0, 0);
  }
  overlay()->SetPopup(nullptr);
}

void OverlayPopup::Place() {
  FiberUiPanel page;
  if (is_shown_ && Lib()->fiber_ui_popup(overlay()->ui(), &page)) {
    PlaceAt(page, /*shows=*/true);
  }
}

void OverlayPopup::CloseByUser() {
  if (closed_) {
    std::move(closed_).Run();
  }
}

void OverlayPopup::SetContentSize(const gfx::Size& size) {
  size_ = size;
  Send();
}

void OverlayPopup::Show() {
  if (!overlay() || !overlay()->ui()) {
    CloseByUser();
    return;
  }
  is_shown_ = true;
  SetPage(page_);
  Send();
  // At its size from the start, though the UI has yet to draw.
  PlaceAt({.width = static_cast<float>(size_.width()),
           .height = static_cast<float>(size_.height())},
          /*shows=*/true);
}

void OverlayPopup::Send() {
  if (is_shown_ && overlay() && overlay()->ui()) {
    Lib()->fiber_ui_set_popup(overlay()->ui(), extension_id_.c_str(),
                              size_.width(), size_.height());
  }
}

OverlayExtensions::OverlayExtensions(base::WeakPtr<UiOverlay> overlay)
    : overlay_(std::move(overlay)) {
  overlay_->SetExtensions(this);
}

OverlayExtensions::~OverlayExtensions() {
  if (overlay_) {
    overlay_->SetExtensions(nullptr);
  }
}

void OverlayExtensions::HandleEvent(const FiberUiEvent& event) {
  const std::string id = event.text;
  switch (event.kind) {
    case FIBER_UI_RUN_EXTENSION:
      toolbar_->RunAction(id, /*from_menu=*/event.index);
      break;
    case FIBER_UI_PIN_EXTENSION:
      toolbar_->SetActionPinned(id, event.index);
      break;
    case FIBER_UI_EXTENSION_MENU:
      ShowMenuAt(id, gfx::Point(event.index, event.tab));
      break;
    case FIBER_UI_MANAGE_EXTENSIONS:
      toolbar_->ManageExtensions();
      break;
  }
}

void OverlayExtensions::Send() {
  if (!overlay_ || !overlay_->ui()) {
    return;
  }
  std::vector<ExtensionData> data(extensions_.size());
  std::vector<FiberUiExtension> extensions;
  for (size_t i = 0; i < extensions_.size(); ++i) {
    const ExtensionState& extension = extensions_[i];
    data[i] = {
        .name = base::UTF16ToUTF8(extension.name),
        .tooltip = base::UTF16ToUTF8(extension.tooltip),
        .badge = base::UTF16ToUTF8(extension.badge_text),
        .icon = CopyPixels(extension.icon, overlay_->scale()),
    };
    extensions.push_back({
        .id = extension.id.c_str(),
        .name = data[i].name.c_str(),
        .tooltip = data[i].tooltip.c_str(),
        .icon = data[i].icon.bgra.data(),
        .icon_size = data[i].icon.size,
        .badge = data[i].badge.c_str(),
        .badge_ink = ToRgba(extension.badge_text_color),
        .badge_fill = ToRgba(extension.badge_background_color),
        .enabled = extension.enabled,
        .pinned = extension.pinned,
        .can_pin = extension.can_toggle_pin,
    });
  }
  std::vector<const char*> pinned;
  for (const std::string& id : pinned_ids_) {
    pinned.push_back(id.c_str());
  }
  Lib()->fiber_ui_set_extensions(overlay_->ui(), extensions.data(),
                                 extensions.size(), pinned.data(),
                                 pinned.size());
}

void OverlayExtensions::SetToolbar(FiberExtensionsToolbar* toolbar) {
  toolbar_ = toolbar;
}

void OverlayExtensions::SetExtensions(
    const std::vector<ExtensionState>& extensions,
    const std::vector<std::string>& pinned_ids) {
  extensions_ = extensions;
  pinned_ids_ = pinned_ids;
  Send();
}

void OverlayExtensions::ToggleMenu() {
  if (overlay_) {
    overlay_->ToggleExtensionsMenu();
  }
}

void OverlayExtensions::CloseMenu() {
  if (overlay_ && overlay_->ui()) {
    Lib()->fiber_ui_show_extensions(overlay_->ui(), false);
  }
}

void OverlayExtensions::ShowMenuFor(const std::string& id) {
  if (overlay_) {
    ShowMenuAt(id, overlay_->pointer());
  }
}

void OverlayExtensions::ShowMenuAt(const std::string& id,
                                   const gfx::Point& in_window) {
  ui::MenuModel* model = overlay_ ? toolbar_->GetActionMenu(id) : nullptr;
  if (!model) {
    return;
  }
  auto items = std::make_unique<MenuItems>(model);
  if (items->items().empty()) {
    return;
  }
  const std::vector<MenuItem> shown = items->items();
  model->MenuWillShow();
  overlay_->ShowMenu(
      shown, overlay_->ToScreen(in_window),
      base::BindOnce(
          [](std::unique_ptr<MenuItems> items,
             base::WeakPtr<ui::MenuModel> model, std::optional<int> item_id) {
            if (item_id) {
              items->Activate(*item_id, ui::EF_NONE);
            }
            if (model) {
              model->MenuWillClose();
            }
          },
          std::move(items), model->AsWeakPtr()));
}

std::unique_ptr<ExtensionPopupUI> OverlayExtensions::CreatePopup(
    const std::string& id,
    content::WebContents* page,
    base::OnceClosure closed) {
  return std::make_unique<OverlayPopup>(overlay_, id, page->GetNativeView(),
                                        std::move(closed));
}

}  // namespace fiber
