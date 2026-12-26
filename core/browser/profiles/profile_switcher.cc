#include "fiber/browser/profiles/profile_switcher.h"

#include <memory>
#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "base/files/file_path.h"
#include "base/functional/bind.h"
#include "base/memory/weak_ptr.h"
#include "base/scoped_observation.h"
#include "base/task/sequenced_task_runner.h"
#include "base/task/thread_pool.h"
#include "chrome/browser/browser_process.h"
#include "chrome/browser/profiles/profile.h"
#include "chrome/browser/profiles/profile_attributes_entry.h"
#include "chrome/browser/profiles/profile_attributes_storage.h"
#include "chrome/browser/profiles/profile_avatar_icon_util.h"
#include "chrome/browser/profiles/profile_manager.h"
#include "chrome/browser/profiles/profile_window.h"
#include "chrome/browser/ui/browser_window.h"
#include "chrome/browser/ui/browser_window/public/browser_window_interface.h"
#include "chrome/browser/ui/browser_window/public/browser_window_interface_iterator.h"
#include "fiber/browser/hooks/browser_window_factory.h"
#include "fiber/browser/profiles/chrome_import.h"
#include "fiber/browser/profiles/profile_switcher_ui.h"
#include "fiber/browser/window/fiber_browser_window.h"

namespace fiber {

namespace {

void OnNewProfileInitialized(size_t avatar_index, Profile* profile) {
  if (!profile) {
    return;
  }
  // Clears Chrome's note that the profile has the avatar it was given, not
  // one the user chose.
  profiles::SetDefaultProfileAvatarIndex(profile, avatar_index);
  profiles::OpenBrowserWindowForProfile(base::DoNothing(),
                                        /*always_create=*/false,
                                        /*is_new_profile=*/false,
                                        /*open_command_line_urls=*/false,
                                        profile);
}

// The switcher that's up, which it keeps up to date with the profiles. Owns
// itself until the UI is gone.
class ProfileSwitcher : public ProfileSwitcherUI::Delegate,
                        public ProfileAttributesStorageObserver {
 public:
  static ProfileSwitcher* current() { return current_; }

  static void Open(base::WeakPtr<BrowserWindowInterface> browser,
                   ProfileSwitcherPage page,
                   std::vector<ChromeProfile> chrome_profiles);

  ProfileSwitcher(const ProfileSwitcher&) = delete;
  ProfileSwitcher& operator=(const ProfileSwitcher&) = delete;
  ~ProfileSwitcher() override;

  void Close();

  // ProfileSwitcherUI::Delegate:
  void SwitchToProfile(const base::FilePath& path) override;
  void CreateProfile(const std::u16string& name, size_t avatar_index) override;
  void Import(size_t source_index) override;
  void DidClose() override;

  // ProfileAttributesStorageObserver:
  void OnProfileAdded(const base::FilePath& profile_path) override;
  void OnProfileWasRemoved(const base::FilePath& profile_path,
                           const std::u16string& profile_name) override;
  void OnProfileNameChanged(const base::FilePath& profile_path,
                            const std::u16string& old_profile_name) override;
  void OnProfileAvatarChanged(const base::FilePath& profile_path) override;
  void OnProfileIsOmittedChanged(const base::FilePath& profile_path) override;

 private:
  ProfileSwitcher(BrowserWindowInterface* browser,
                  ProfileSwitcherPage page,
                  std::vector<ChromeProfile> chrome_profiles);

  static ProfileAttributesStorage& Storage();
  std::vector<ProfileState> ProfileStates() const;
  void UpdateProfiles();
  void OnImportProgress(const std::u16string& step);
  void OnImportDone(std::optional<std::u16string> error);

  static inline ProfileSwitcher* current_ = nullptr;

  // Empty in an Incognito window, whose profile isn't one of these.
  base::FilePath current_profile_path_;
  std::vector<ChromeProfile> chrome_profiles_;
  base::ScopedObservation<ProfileAttributesStorage,
                          ProfileAttributesStorageObserver>
      observation_{this};
  std::unique_ptr<ProfileSwitcherUI> ui_;
  base::WeakPtrFactory<ProfileSwitcher> weak_factory_{this};
};

}  // namespace

ProfileSwitcherContent::ProfileSwitcherContent() = default;
ProfileSwitcherContent::ProfileSwitcherContent(const ProfileSwitcherContent&) =
    default;
ProfileSwitcherContent& ProfileSwitcherContent::operator=(
    const ProfileSwitcherContent&) = default;
ProfileSwitcherContent::~ProfileSwitcherContent() = default;

// static
void ProfileSwitcher::Open(base::WeakPtr<BrowserWindowInterface> browser,
                           ProfileSwitcherPage page,
                           std::vector<ChromeProfile> chrome_profiles) {
  if (!browser) {
    return;
  }
  CloseProfileSwitcher();
  current_ =
      new ProfileSwitcher(browser.get(), page, std::move(chrome_profiles));
}

ProfileSwitcher::ProfileSwitcher(BrowserWindowInterface* browser,
                                 ProfileSwitcherPage page,
                                 std::vector<ChromeProfile> chrome_profiles)
    : chrome_profiles_(std::move(chrome_profiles)) {
  Profile* profile = browser->GetProfile();
  if (!profile->IsOffTheRecord()) {
    current_profile_path_ = profile->GetPath();
  }
  observation_.Observe(&Storage());

  ProfileSwitcherContent content;
  content.profiles = ProfileStates();
  content.new_profile_avatar_index =
      Storage().ChooseAvatarIconIndexForNewProfile();
  content.import_sources = chrome_profiles_;
  content.page = page;
  ui_ = FiberBrowserWindow::FromNativeWindow(
            browser->GetWindow()->GetNativeWindow())
            ->ShowProfileSwitcher(content, this);
}

ProfileSwitcher::~ProfileSwitcher() = default;

void ProfileSwitcher::SwitchToProfile(const base::FilePath& path) {
  ProfileAttributesEntry* entry = Storage().GetProfileAttributesWithPath(path);
  // A locked profile opens Chrome's Profile Picker to sign in, which Fiber
  // can't.
  if (!entry || entry->IsSigninRequired() || path == current_profile_path_) {
    return;
  }
  profiles::SwitchToProfile(path, /*always_create=*/false);
}

void ProfileSwitcher::CreateProfile(const std::u16string& name,
                                    size_t avatar_index) {
  if (name.empty()) {
    return;
  }
  if (!profiles::IsDefaultAvatarIconIndex(avatar_index)) {
    avatar_index = profiles::GetPlaceholderAvatarIndex();
  }
  ProfileManager::CreateMultiProfileAsync(
      name, avatar_index, /*is_hidden=*/false,
      base::BindOnce(&OnNewProfileInitialized, avatar_index));
}

void ProfileSwitcher::Import(size_t source_index) {
  if (source_index >= chrome_profiles_.size()) {
    return;
  }
  ImportChromeProfile(chrome_profiles_[source_index],
                      base::BindRepeating(&ProfileSwitcher::OnImportProgress,
                                          weak_factory_.GetWeakPtr()),
                      base::BindOnce(&ProfileSwitcher::OnImportDone,
                                     weak_factory_.GetWeakPtr()));
}

// The UI may still be on the stack.
void ProfileSwitcher::DidClose() {
  if (current_ == this) {
    current_ = nullptr;
  }
  weak_factory_.InvalidateWeakPtrs();
  observation_.Reset();
  base::SequencedTaskRunner::GetCurrentDefault()->DeleteSoon(FROM_HERE, this);
}

void ProfileSwitcher::Close() {
  ui_->Close();
}

void ProfileSwitcher::OnProfileAdded(const base::FilePath& profile_path) {
  UpdateProfiles();
}

void ProfileSwitcher::OnProfileWasRemoved(const base::FilePath& profile_path,
                                          const std::u16string& profile_name) {
  UpdateProfiles();
}

void ProfileSwitcher::OnProfileNameChanged(
    const base::FilePath& profile_path,
    const std::u16string& old_profile_name) {
  UpdateProfiles();
}

void ProfileSwitcher::OnProfileAvatarChanged(
    const base::FilePath& profile_path) {
  UpdateProfiles();
}

void ProfileSwitcher::OnProfileIsOmittedChanged(
    const base::FilePath& profile_path) {
  UpdateProfiles();
}

// static
ProfileAttributesStorage& ProfileSwitcher::Storage() {
  return g_browser_process->profile_manager()->GetProfileAttributesStorage();
}

// In the order of Chrome's Profiles menu, less those Chrome leaves out of it
// (being set up, or about to be deleted).
std::vector<ProfileState> ProfileSwitcher::ProfileStates() const {
  std::vector<ProfileState> states;
  for (ProfileAttributesEntry* entry :
       Storage().GetAllProfilesAttributesSortedByNameWithCheck()) {
    if (!entry->IsOmitted()) {
      states.push_back({
          .path = entry->GetPath(),
          .name = entry->GetName(),
          .avatar_index = entry->GetAvatarIconIndex(),
          .is_current = entry->GetPath() == current_profile_path_,
      });
    }
  }
  return states;
}

void ProfileSwitcher::UpdateProfiles() {
  ui_->SetProfiles(ProfileStates());
}

void ProfileSwitcher::OnImportProgress(const std::u16string& step) {
  ui_->SetImportProgress(step);
}

void ProfileSwitcher::OnImportDone(std::optional<std::u16string> error) {
  if (error) {
    ui_->SetImportFailure(*error);
  } else {
    Close();
  }
}

void ShowProfileSwitcher(BrowserWindowInterface* browser,
                         ProfileSwitcherPage page) {
  // Chrome's profiles are read from disk first, to offer them for import.
  base::ThreadPool::PostTaskAndReplyWithResult(
      FROM_HERE, {base::MayBlock(), base::TaskPriority::USER_BLOCKING},
      base::BindOnce(&FindChromeProfiles),
      base::BindOnce(&ProfileSwitcher::Open, browser->GetWeakPtr(), page));
}

void ShowProfileSwitcher(ProfileSwitcherPage page, bool may_open_window) {
  BrowserWindowInterface* browser =
      GetLastActiveBrowserWindowInterfaceWithAnyProfile();
  if (browser && IsFiberBrowser(browser) &&
      browser->GetType() == BrowserWindowInterface::TYPE_NORMAL) {
    ShowProfileSwitcher(browser, page);
    return;
  }
  if (!may_open_window) {
    return;
  }
  ProfileManager* manager = g_browser_process->profile_manager();
  const base::FilePath path = manager->GetLastUsedProfileDir();
  ProfileAttributesEntry* entry =
      manager->GetProfileAttributesStorage().GetProfileAttributesWithPath(path);
  if (!entry || entry->IsSigninRequired()) {
    return;
  }
  profiles::SwitchToProfile(
      path, /*always_create=*/false,
      base::BindOnce(
          [](ProfileSwitcherPage page, BrowserWindowInterface* browser) {
            if (browser) {
              ShowProfileSwitcher(browser, page);
            }
          },
          page));
}

void CloseProfileSwitcher() {
  if (ProfileSwitcher* switcher = ProfileSwitcher::current()) {
    switcher->Close();
  }
}

}  // namespace fiber
