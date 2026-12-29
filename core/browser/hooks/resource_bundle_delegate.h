#ifndef FIBER_BROWSER_HOOKS_RESOURCE_BUNDLE_DELEGATE_H_
#define FIBER_BROWSER_HOOKS_RESOURCE_BUNDLE_DELEGATE_H_

#include "ui/base/resource/resource_bundle.h"

namespace fiber {

// Gives Fiber's mark for Chrome's product logos (the About page's, among
// others), and on the Mac, Fiber's avatars for Chrome's default profile ones.
// InitResourceBundleAndDetermineLocale() passes it to ResourceBundle.
ui::ResourceBundle::Delegate* GetResourceBundleDelegate();

}  // namespace fiber

#endif  // FIBER_BROWSER_HOOKS_RESOURCE_BUNDLE_DELEGATE_H_
