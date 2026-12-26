#ifndef FIBER_BROWSER_OVERLAY_OVERLAY_PROFILE_SWITCHER_H_
#define FIBER_BROWSER_OVERLAY_OVERLAY_PROFILE_SWITCHER_H_

#include <string>
#include <vector>

#include "base/memory/raw_ptr.h"
#include "base/memory/weak_ptr.h"
#include "fiber/browser/profiles/profile_switcher_ui.h"

struct FiberUi;
struct FiberUiEvent;

namespace fiber {

class UiOverlay;

// The profile switcher in a UiOverlay, which it may outlive.
class OverlayProfileSwitcher : public ProfileSwitcherUI {
 public:
  // `delegate` outlives this.
  OverlayProfileSwitcher(base::WeakPtr<UiOverlay> overlay,
                         const ProfileSwitcherContent& content,
                         Delegate* delegate);
  OverlayProfileSwitcher(const OverlayProfileSwitcher&) = delete;
  OverlayProfileSwitcher& operator=(const OverlayProfileSwitcher&) = delete;
  ~OverlayProfileSwitcher() override;

  // Before it shows there.
  void SendTo(FiberUi* ui, float scale);
  void HandleEvent(const FiberUiEvent& event);
  // The overlay shows something else, or is going. Tells the delegate, but not
  // from within this: that may destroy it.
  void DidCloseSoon();

  // ProfileSwitcherUI:
  void SetProfiles(const std::vector<ProfileState>& profiles) override;
  void SetImportProgress(const std::u16string& step) override;
  void SetImportFailure(const std::u16string& message) override;
  void Close() override;

 private:
  void SendProfiles();
  void SendImportSources();
  void SendImportState(const std::u16string& text, bool failed);
  void DidClose();

  const base::WeakPtr<UiOverlay> overlay_;
  ProfileSwitcherContent content_;
  const raw_ptr<Delegate> delegate_;
  raw_ptr<FiberUi> ui_ = nullptr;
  base::WeakPtrFactory<OverlayProfileSwitcher> weak_factory_{this};
};

}  // namespace fiber

#endif  // FIBER_BROWSER_OVERLAY_OVERLAY_PROFILE_SWITCHER_H_
