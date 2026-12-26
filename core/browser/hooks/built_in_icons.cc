#include "fiber/browser/hooks/built_in_icons.h"

#include <optional>
#include <utility>
#include <vector>

#include "base/memory/ref_counted_memory.h"
#include "build/build_config.h"
#include "fiber/browser/overlay/ui_library.h"
#include "ui/gfx/codec/png_codec.h"
#include "ui/gfx/geometry/size.h"

namespace fiber {

scoped_refptr<base::RefCountedMemory> BuiltInPageIcon(const std::string& host,
                                                      int pixels) {
  std::vector<uint8_t> rgba(4 * pixels * pixels);
  if (!Lib() ||
      !Lib()->fiber_draw_page_icon(host.c_str(), pixels, rgba.data())) {
    return nullptr;
  }
  std::optional<std::vector<uint8_t>> png = gfx::PNGCodec::Encode(
      rgba.data(), gfx::PNGCodec::FORMAT_RGBA, gfx::Size(pixels, pixels),
      4 * pixels, /*discard_transparency=*/false, /*comments=*/{});
  return png ? base::MakeRefCounted<base::RefCountedBytes>(*std::move(png))
             : nullptr;
}

#if !BUILDFLAG(IS_MAC)
// The Mac's are Apple's symbols (profiles/avatars_mac.mm).
scoped_refptr<base::RefCountedMemory> BuiltInAvatar(size_t index, int pixels) {
  return nullptr;
}

std::u16string BuiltInAvatarLabel(size_t index) {
  return std::u16string();
}
#endif

}  // namespace fiber
