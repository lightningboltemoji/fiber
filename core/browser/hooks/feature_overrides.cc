#include "fiber/browser/hooks/feature_overrides.h"

#include <functional>

#include "chrome/browser/media/router/media_router_feature.h"
#include "chrome/browser/preloading/prefetch/search_prefetch/field_trial_settings.h"
#include "chrome/browser/preloading/preloading_features.h"
#include "chrome/browser/ui/ui_features.h"
#include "chrome/common/chrome_features.h"
#include "components/autofill/core/common/autofill_features.h"
#include "components/autofill/core/common/autofill_payments_features.h"
#include "components/contextual_tasks/public/features.h"
#include "components/feature_engagement/public/feature_constants.h"
#include "components/omnibox/browser/aim_eligibility_service_features.h"
#include "components/omnibox/common/omnibox_features.h"
#include "components/optimization_guide/core/delivery/prediction_model_component_configs.h"
#include "components/password_manager/core/browser/features/password_features.h"
#include "components/password_manager/core/common/remote_actor/remote_actor_features.h"
#include "components/security_interstitials/core/features.h"
#include "components/signin/public/base/signin_switches.h"
#include "content/public/common/content_features.h"
#include "device/fido/public/features.h"
#include "extensions/common/extension_features.h"
#include "third_party/blink/public/common/features_generated.h"
#include "ui/accessibility/accessibility_features.h"

namespace fiber {

void AddFeatureOverrides(
    std::vector<base::FeatureList::FeatureOverrideInfo>& overrides) {
  const base::Feature* disabled[] = {
      // The omnibox's requests to the search engine before the user searches:
      // a results page loaded in the background.
      &features::kPrewarm,
      // Results for the top suggestion, and the selected one.
      &kSearchPrefetchServicePrefetching,
      &kSearchNavigationPrefetch,
      // A compression dictionary.
      &kAutocompleteDictionaryPreload,
      // The user's location, sent with searches once the engine has the
      // permission.
      &omnibox::kPlatformAgnosticXGeo,
      // Google's AI Mode, and the request asking Google whether the user can
      // have it.
      &omnibox::kAimEnabled,
      // Gemini in Chrome (Glic), whose pages Fiber cuts. On, Chrome offers it
      // even to signed-out profiles.
      &features::kGlic,
      // Glic's component extension, which google.com's pages can message.
      &extensions_features::kApiGlicPrivate,
      // Sharing saved passwords with Gemini and Search's agent: uploads them
      // to Google, and asks in a views dialog.
      &password_manager::features::kRemoteActorCredentialSharing,
      &password_manager::features::kRemoteActorCredentialSharingSearch,
      // Contextual tasks' side panel, and the Lens results that go to it: its
      // throttle takes AI Mode pages out of the tab, for a panel Fiber doesn't
      // have.
      &contextual_tasks::kContextualTasksSidePanel,
      // HTTPS-First's views dialog; its warning page shows in the tab instead.
      &security_interstitials::features::kHttpsFirstDialogUi,
      // Web APIs whose only UI is views', so pages don't find them: Payment
      // Request, digital credentials, and Cast with the Presentation API.
      // Patches cut their code, so turned back on with a flag they fail (Cast
      // crashes).
      &features::kWebPayments,
      &features::kWebIdentityDigitalCredentials,
      &features::kWebIdentityDigitalCredentialsCreation,
      &media_router::kMediaRouter,
      // The email verification protocol: its only UI is a views popup, and it
      // asks the address's provider (Google, for Gmail) first.
      &features::kEmailVerificationProtocol,
      // WebAuthn's ambient sign-in, whose credential picker is a views bubble.
      &device::kWebAuthnAmbientSignin,
      // Chrome's infobar about restoring on startup: Fiber restores by
      // default, and has no infobars.
      &features::kSessionRestoreInfobar,
      // Google Wallet's passes, from a Google account. For them every new tab
      // asks macOS about Touch ID: a few ms on the main thread, the first at
      // startup.
      &autofill::features::kAutofillAiWalletPrivatePasses,
      // Google Wallet's offers, from a Google account, and their views bubble.
      &autofill::features::kAutofillEnableWalletDirectOffers,
      &autofill::features::kAutofillEnableWalletDirectOffersNotificationBubble,
      // A model from Google that classifies password forms, downloaded unasked.
      &password_manager::features::kPasswordFormClientsideClassifier,
      // Promos for Chrome's split view's toolbar button, which Fiber's split
      // doesn't have.
      &feature_engagement::kIPHSideBySidePinnableFeature,
      &feature_engagement::kIPHSideBySideTabSwitchFeature,
      // navigator.install() and <install>: Fiber doesn't install pages as
      // apps, so pages don't find them.
      &blink::features::kWebAppInstallation,
      &blink::features::kInstallElement,
      // An install dialog with custom views, which Fiber's prompts can't show.
      &features::kWebAppInstallDialog,
      // Pinning an extension as it installs: Fiber's install prompt offers it.
      &features::kExtensionsPinnedByDefault,
      // chrome.sidebar, for extensions' panels beside the page, which Fiber
      // doesn't have.
      &extensions_features::kApiSidebar,
      // A views dialog the Profiles menu's Edit… would open in place of the
      // settings page.
      &switches::kReplaceManageProfileWithDialog,
      // Reading mode's chip, which the omnibar doesn't have.
      &features::kReadAnythingOmniboxChip,
      // Downloads permission prediction models Fiber's prompts don't use.
      &optimization_guide::kPredictionModelComponentDelivery,
      // Restarting unasked as the screen locks, once a newer version is
      // installed.
      &features::kSmartRestartLockScreen,
  };
  for (const base::Feature* feature : disabled) {
    overrides.emplace_back(std::cref(*feature),
                           base::FeatureList::OVERRIDE_DISABLE_FEATURE);
  }
}

}  // namespace fiber
