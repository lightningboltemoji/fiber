#include "fiber/browser/hooks/profile_pref_defaults.h"

#include "base/values.h"
#include "chrome/browser/prefs/session_startup_pref.h"
#include "chrome/common/pref_names.h"
#include "components/pref_registry/pref_registry_syncable.h"
#include "fiber/browser/pins/pin_store.h"
#include "fiber/browser/sessions/crash_restore.h"

namespace fiber {

void SetProfilePrefDefaults(user_prefs::PrefRegistrySyncable* registry) {
  // "Continue where you left off", as after a crash (hooks/crash_restore.h).
  registry->SetDefaultPrefValue(
      prefs::kRestoreOnStartup,
      base::Value(SessionStartupPref::kPrefValueLast));
  // "Autocomplete searches and URLs": off, so what's typed isn't sent to the
  // search engine. Suggestions come from history, bookmarks and tabs.
  registry->SetDefaultPrefValue(prefs::kSearchSuggestEnabled,
                                base::Value(false));
  // Printing goes straight to the system's print panel, not Chrome's print
  // preview.
  registry->SetDefaultPrefValue(prefs::kPrintPreviewDisabled,
                                base::Value(true));
  // Chrome's sharing hub, a views bubble: off, and with it the omnibar's
  // "Share this page". Sharing goes through the Mac's Share menu.
  registry->SetDefaultPrefValue(prefs::kDesktopSharingHubEnabled,
                                base::Value(false));
  // "Ask where to save each file before downloading": on, so a download
  // goes where the user picks rather than straight to the Downloads folder.
  registry->SetDefaultPrefValue(prefs::kPromptForDownload, base::Value(true));
}

void RegisterProfilePrefs(user_prefs::PrefRegistrySyncable* registry) {
  PinStore::RegisterProfilePrefs(registry);
  RegisterCrashRestorePrefs(registry);
}

}  // namespace fiber
