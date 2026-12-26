#ifndef FIBER_BROWSER_HOOKS_BUILT_IN_ICONS_H_
#define FIBER_BROWSER_HOOKS_BUILT_IN_ICONS_H_

#include <stddef.h>

#include <string>

#include "base/memory/scoped_refptr.h"

namespace base {
class RefCountedMemory;
}

// What Fiber draws in place of Chrome's icons, as PNGs, `pixels` square. Only
// on the main thread.
namespace fiber {

// The icon of the chrome:// page at `host`, in a gray that reads on light and
// dark pages alike. The New Tab page's is Fiber's mark.
scoped_refptr<base::RefCountedMemory> BuiltInPageIcon(const std::string& host,
                                                      int pixels);

// For default avatar `index`, as Chrome numbers them, or null for Chrome's own.
scoped_refptr<base::RefCountedMemory> BuiltInAvatar(size_t index, int pixels);
// Likewise, or empty.
std::u16string BuiltInAvatarLabel(size_t index);

}  // namespace fiber

#endif  // FIBER_BROWSER_HOOKS_BUILT_IN_ICONS_H_
