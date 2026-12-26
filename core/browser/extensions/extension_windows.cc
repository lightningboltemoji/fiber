#include "fiber/browser/extensions/extension_windows.h"

#include <string>

#include "chrome/browser/profiles/profile.h"
#include "chrome/browser/ui/browser_init_state.h"
#include "chrome/browser/ui/browser_window/public/browser_window_interface.h"
#include "chrome/browser/web_applications/web_app_helpers.h"
#include "extensions/browser/extension_registry.h"
#include "extensions/common/extension.h"

namespace fiber {

const extensions::Extension* ExtensionOfWindow(
    BrowserWindowInterface* browser) {
  if (browser->GetType() != BrowserWindowInterface::TYPE_APP_POPUP) {
    return nullptr;
  }
  const std::string id = web_app::GetAppIdFromApplicationName(
      BrowserInitState::From(browser)->create_params().app_name);
  const extensions::Extension* extension =
      extensions::ExtensionRegistry::Get(browser->GetProfile())
          ->enabled_extensions()
          .GetByID(id);
  // Not an app's (a hosted app's, say).
  return extension && extension->is_extension() ? extension : nullptr;
}

}  // namespace fiber
