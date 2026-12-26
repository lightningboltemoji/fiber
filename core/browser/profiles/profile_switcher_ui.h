#ifndef FIBER_BROWSER_PROFILES_PROFILE_SWITCHER_UI_H_
#define FIBER_BROWSER_PROFILES_PROFILE_SWITCHER_UI_H_

#include <string>
#include <vector>

#include "base/files/file_path.h"
#include "fiber/browser/profiles/chrome_import.h"
#include "fiber/browser/profiles/profile_switcher.h"

namespace fiber {

struct ProfileState {
  base::FilePath path;
  std::u16string name;
  // As Chrome numbers its default avatars.
  size_t avatar_index = 0;
  // The profile of the window the switcher is in.
  bool is_current = false;
};

// The profiles, in order, then a new one, and one imported from Chrome if it
// has any.
struct ProfileSwitcherContent {
  ProfileSwitcherContent();
  ProfileSwitcherContent(const ProfileSwitcherContent&);
  ProfileSwitcherContent& operator=(const ProfileSwitcherContent&);
  ~ProfileSwitcherContent();

  std::vector<ProfileState> profiles;
  // The avatar a new profile starts with.
  size_t new_profile_avatar_index = 0;
  std::vector<ChromeProfile> import_sources;
  ProfileSwitcherPage page = ProfileSwitcherPage::kProfiles;
};

// The switcher in a window's UI (WindowUI::ShowProfileSwitcher()): over the
// page, veiled.
class ProfileSwitcherUI {
 public:
  class Delegate {
   public:
    // The switcher closes after either of these.
    virtual void SwitchToProfile(const base::FilePath& path) = 0;
    virtual void CreateProfile(const std::u16string& name,
                               size_t avatar_index) = 0;
    // The switcher shows the progress until it's closed.
    virtual void Import(size_t source_index) = 0;
    // It's gone: the user left it, Close() was called, something took its
    // place, or its window closed.
    virtual void DidClose() = 0;

   protected:
    virtual ~Delegate() = default;
  };

  virtual ~ProfileSwitcherUI() = default;

  virtual void SetProfiles(const std::vector<ProfileState>& profiles) = 0;
  // What the import is doing, like "Copying passwords…".
  virtual void SetImportProgress(const std::u16string& step) = 0;
  // The import stopped; the user can try again or another source.
  virtual void SetImportFailure(const std::u16string& message) = 0;
  virtual void Close() = 0;
};

}  // namespace fiber

#endif  // FIBER_BROWSER_PROFILES_PROFILE_SWITCHER_UI_H_
