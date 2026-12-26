#include "fiber/browser/hooks/web_ui_favicons.h"

#include <cmath>

#include "base/memory/ref_counted_memory.h"
#include "fiber/browser/hooks/built_in_icons.h"
#include "ui/gfx/favicon_size.h"

namespace fiber {

scoped_refptr<base::RefCountedMemory> GetWebUIFavicon(
    const GURL& page_url,
    ui::ResourceScaleFactor scale_factor) {
  if (!HasFiberFavicon(page_url)) {
    return nullptr;
  }
  const int pixel_size = std::lround(
      gfx::kFaviconSize * ui::GetScaleForResourceScaleFactor(scale_factor));
  return BuiltInPageIcon(page_url.GetHost(), pixel_size);
}

}  // namespace fiber
