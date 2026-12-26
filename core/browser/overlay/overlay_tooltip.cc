#include "fiber/browser/overlay/overlay_tooltip.h"

#include "base/functional/bind.h"
#include "third_party/skia/include/core/SkColor.h"
#include "ui/base/metadata/metadata_header_macros.h"
#include "ui/base/metadata/metadata_impl_macros.h"
#include "ui/gfx/canvas.h"
#include "ui/gfx/font_list.h"
#include "ui/gfx/geometry/insets.h"
#include "ui/gfx/render_text.h"
#include "ui/views/background.h"
#include "ui/views/border.h"
#include "ui/views/corewm/tooltip_aura.h"
#include "ui/views/corewm/tooltip_view_aura.h"

namespace fiber {

namespace {

constexpr SkColor kFill = SkColorSetRGB(0x2B, 0x2B, 0x2B);
constexpr SkColor kInk = SkColorSetRGB(0xED, 0xED, 0xED);
constexpr SkColor kEdge = SkColorSetA(SK_ColorWHITE, 0x24);
constexpr int kRadius = 5;
constexpr auto kPadding = gfx::Insets::VH(4, 7);
constexpr int kFontSize = 12;
constexpr int kLineHeight = 16;

class TooltipView : public views::corewm::TooltipViewAura {
  METADATA_HEADER(TooltipView, views::corewm::TooltipViewAura)

 public:
  TooltipView() {
    SetBackground(views::CreateRoundedRectBackground(kFill, kRadius));
    SetBorder(views::CreatePaddedBorder(
        views::CreateRoundedRectBorder(/*thickness=*/1, kRadius, kEdge),
        kPadding - gfx::Insets(1)));
    const gfx::FontList font;
    SetFontList(font.DeriveWithSizeDelta(kFontSize - font.GetFontSize()));
    SetMinLineHeight(kLineHeight);
  }

  // views::corewm::TooltipViewAura:
  void OnPaint(gfx::Canvas* canvas) override {
    // Its own text is in the theme's color.
    std::unique_ptr<gfx::RenderText> text =
        render_text()->CreateInstanceOfSameStyle(render_text()->text());
    text->SetColor(kInk);
    text->SetDisplayRect(GetContentsBounds());
    OnPaintBackground(canvas);
    text->Draw(canvas);
    OnPaintBorder(canvas);
  }
};

BEGIN_METADATA(TooltipView)
END_METADATA

}  // namespace

std::unique_ptr<views::corewm::Tooltip> CreateTooltip() {
  return std::make_unique<views::corewm::TooltipAura>(base::BindRepeating(
      []() -> std::unique_ptr<views::corewm::TooltipViewAura> {
        return std::make_unique<TooltipView>();
      }));
}

}  // namespace fiber
