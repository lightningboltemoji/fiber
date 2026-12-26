#include "fiber/browser/sessions/crash_restore.h"

#include <memory>
#include <utility>

#include "base/command_line.h"
#include "base/functional/bind.h"
#include "base/memory/raw_ptr.h"
#include "base/memory/weak_ptr.h"
#include "base/supports_user_data.h"
#include "base/time/time.h"
#include "base/timer/timer.h"
#include "chrome/browser/prefs/session_startup_pref.h"
#include "chrome/browser/profiles/profile.h"
#include "chrome/browser/sessions/exit_type_service.h"
#include "chrome/browser/sessions/session_restore.h"
#include "chrome/browser/ui/browser_window/public/browser_window_interface.h"
#include "chrome/browser/ui/startup/startup_browser_creator.h"
#include "components/pref_registry/pref_registry_syncable.h"
#include "components/prefs/pref_service.h"
#include "fiber/browser/hooks/crash_restore.h"
#include "fiber/browser/sessions/restore_prompt.h"
#include "ui/base/base_window.h"

namespace fiber {

namespace {

constexpr char kRestoringAfterCrashPref[] = "fiber.restoring_after_crash";
// How long a restore after a crash is under way: a crash after this is taken
// as one of its own.
constexpr base::TimeDelta kRestoreSettleTime = base::Minutes(1);

const char kUserDataKey[] = "fiber.crash_restore";

// What the profile's launch does about its last session's crash.
class CrashRestore : public base::SupportsUserData::Data {
 public:
  static CrashRestore* FromProfile(Profile* profile) {
    auto* restore =
        static_cast<CrashRestore*>(profile->GetUserData(kUserDataKey));
    if (!restore) {
      auto owned = std::make_unique<CrashRestore>(profile);
      restore = owned.get();
      profile->SetUserData(kUserDataKey, std::move(owned));
    }
    return restore;
  }

  explicit CrashRestore(Profile* profile) : prefs_(profile->GetPrefs()) {
    const bool crashed =
        ExitTypeService::GetLastSessionExitType(profile) == ExitType::kCrashed;
    is_loop_ = crashed && prefs_->GetBoolean(kRestoringAfterCrashPref);
    prefs_->ClearPref(kRestoringAfterCrashPref);
    restores_ = crashed && !is_loop_ &&
                StartupBrowserCreator::GetSessionStartupPref(
                    *base::CommandLine::ForCurrentProcess(), profile)
                    .ShouldRestoreLastSession();
    if (restores_) {
      StartRestoring();
    }
    // ExitTypeService has just marked this session as open, in prefs written
    // seconds later: now, so a crash sooner counts as one next launch.
    prefs_->CommitPendingWrite();
  }

  bool restores() const { return restores_; }
  // The last session crashed while restoring after the one before did.
  bool is_loop() const { return is_loop_; }

  void StartRestoring() {
    prefs_->SetBoolean(kRestoringAfterCrashPref, true);
    // Now, since the crash it's for would come before the prefs' own write.
    prefs_->CommitPendingWrite();
    settle_timer_.Start(
        FROM_HERE, kRestoreSettleTime,
        base::BindOnce(&CrashRestore::OnSettled, base::Unretained(this)));
  }

 private:
  void OnSettled() { prefs_->ClearPref(kRestoringAfterCrashPref); }

  const raw_ptr<PrefService> prefs_;
  bool is_loop_ = false;
  bool restores_ = false;
  base::OneShotTimer settle_timer_;
};

void OnRestorePromptAnswered(base::WeakPtr<BrowserWindowInterface> browser,
                             std::unique_ptr<ExitTypeService::CrashedLock> lock,
                             bool reopen) {
  if (reopen && browser) {
    CrashRestore::FromProfile(browser->GetProfile())->StartRestoring();
    SessionRestore::RestoreSessionAfterCrash(browser.get());
  }
}

}  // namespace

bool RestoresAfterCrash(Profile* profile) {
  return !profile->IsOffTheRecord() &&
         CrashRestore::FromProfile(profile)->restores();
}

void OfferRestoreAfterCrash(BrowserWindowInterface* browser) {
  Profile* profile = browser->GetProfile();
  if (profile->IsOffTheRecord()) {
    return;
  }
  // Until it's answered, Chrome keeps the session that crashed. The lock goes
  // once a restore has started, so the crash is only taken as dealt with once
  // that's done (see ExitTypeService).
  std::unique_ptr<ExitTypeService::CrashedLock> lock;
  if (ExitTypeService* service =
          ExitTypeService::GetInstanceForProfile(profile)) {
    lock = service->CreateCrashedLock();
  }
  ShowRestorePrompt(browser->GetWindow()->GetNativeWindow(),
                    CrashRestore::FromProfile(profile)->is_loop(),
                    base::BindOnce(&OnRestorePromptAnswered,
                                   browser->GetWeakPtr(), std::move(lock)));
}

void RegisterCrashRestorePrefs(user_prefs::PrefRegistrySyncable* registry) {
  registry->RegisterBooleanPref(kRestoringAfterCrashPref, false);
}

}  // namespace fiber
