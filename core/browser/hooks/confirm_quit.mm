#include "fiber/browser/hooks/confirm_quit.h"

#import <AppKit/AppKit.h>

#include <algorithm>

#include "base/apple/foundation_util.h"
#include "base/functional/bind.h"
#include "base/memory/weak_ptr.h"
#include "base/no_destructor.h"
#include "base/strings/sys_string_conversions.h"
#include "chrome/app/chrome_command_ids.h"
#import "chrome/browser/chrome_browser_application_mac.h"
#include "chrome/browser/ui/browser_window.h"
#include "chrome/browser/ui/browser_window/public/browser_window_interface.h"
#include "chrome/browser/ui/browser_window/public/browser_window_interface_iterator.h"
#include "chrome/browser/ui/browser_window/public/create_browser_window.h"
#include "chrome/grit/generated_resources.h"
#include "fiber/browser/downloads/downloads_wait.h"
#import "fiber/browser/window/fiber_window_mac.h"
#include "ui/base/accelerators/accelerator.h"
#include "ui/base/l10n/l10n_util_mac.h"
#include "ui/events/cocoa/cocoa_event_utils.h"
#include "ui/events/keycodes/keyboard_code_conversion_mac.h"

namespace fiber {

namespace {

// The app menu's Quit item, or Command-Q's if it has none.
NSMenuItem* QuitMenuItem() {
  NSMenu* app_menu = [NSApp.mainMenu itemAtIndex:0].submenu;
  for (NSMenuItem* item in app_menu.itemArray) {
    if (item.tag == IDC_EXIT) {
      return item;
    }
  }
  NSMenuItem* item =
      [[NSMenuItem alloc] initWithTitle:@""
                                 action:@selector(commandDispatch:)
                          keyEquivalent:@"q"];
  item.tag = IDC_EXIT;
  item.keyEquivalentModifierMask = NSEventModifierFlagCommand;
  return item;
}

// How long the user holds the shortcut to fill the veil from empty, and how
// long a full one takes to drain.
constexpr NSTimeInterval kHoldDuration = 0.325;
constexpr NSTimeInterval kDrainDuration = 1.6;
// How often the wait checks on the key.
constexpr NSTimeInterval kPollInterval = 0.1;
constexpr NSTimeInterval kFadeDuration = 0.1;
constexpr NSTimeInterval kStaleEventAge = 2;

// How full the veil was when the user last let go, and when that was.
double g_released_level = 0;
NSDate* g_release;

double LevelAt(NSDate* date) {
  return g_release ? std::max(0.0, g_released_level -
                                       [date timeIntervalSinceDate:g_release] /
                                           kDrainDuration)
                   : 0;
}

void SetVeils(double amount, NSTimeInterval duration) {
  for (NSWindow* window in NSApp.windows) {
    [base::apple::ObjCCast<FiberWindow>(window) setVeil:amount
                                               duration:duration];
  }
}

void SetWindowsAlpha(double alpha) {
  [NSAnimationContext runAnimationGroup:^(NSAnimationContext* context) {
    context.duration = kFadeDuration;
    for (NSWindow* window in NSApp.windows) {
      if ([window isKindOfClass:[FiberWindow class]]) {
        window.animator.alphaValue = alpha;
        window.attachedSheet.animator.alphaValue = alpha;
      }
    }
  }];
}

// Pumps key-ups until `key` is up, fading the windows out (and returning true)
// if it stays down past `deadline`. Then drops queued events, or the held key
// would repeat the shortcut in the next active app.
bool WaitForKeyUp(unsigned short key, NSDate* deadline) {
  bool is_past = false;
  NSEvent* last = nil;
  do {
    last = [NSApp
        nextEventMatchingMask:NSEventMaskKeyUp
                    untilDate:[NSDate
                                  dateWithTimeIntervalSinceNow:kPollInterval]
                       inMode:NSEventTrackingRunLoopMode
                      dequeue:YES];
    if (!is_past && deadline.timeIntervalSinceNow <= 0) {
      is_past = true;
      SetWindowsAlpha(0);
    }
  } while (CGEventSourceKeyState(kCGEventSourceStateCombinedSessionState, key));
  [NSApp discardEventsMatchingMask:NSEventMaskAny beforeEvent:last];
  return is_past;
}

}  // namespace

// Holding the shortcut quits. A veil fills every window while it's held, and
// drains when it's let go; another press fills it from wherever it had drained
// to.
bool ConfirmQuit(NSEvent* event) {
  // Only a press as it happens is held. A quit that comes later, while the
  // press is still the app's current event (one that waited for downloads,
  // say), goes ahead.
  if (NSProcessInfo.processInfo.systemUptime - event.timestamp >
      kStaleEventAge) {
    return true;
  }
  NSDate* pressed = [NSDate date];
  const double level = LevelAt(pressed);
  const NSTimeInterval fill = (1 - level) * kHoldDuration;
  SetVeils(1, fill);
  // VoiceOver says nothing on its own about why the app didn't quit.
  NSAccessibilityPostNotificationWithUserInfo(
      NSApp.mainWindow ?: (id)NSApp,
      NSAccessibilityAnnouncementRequestedNotification, @{
        NSAccessibilityAnnouncementKey : l10n_util::GetNSStringF(
            IDS_CONFIRM_TO_QUIT_DESCRIPTION,
            base::SysNSStringToUTF16(QuitKeyCommandString())),
        NSAccessibilityPriorityKey : @(NSAccessibilityPriorityHigh),
      });
  if (WaitForKeyUp(event.keyCode, [pressed dateByAddingTimeInterval:fill])) {
    g_released_level = 0;
    return true;
  }
  g_release = [NSDate date];
  g_released_level = std::min(
      1.0, level + [g_release timeIntervalSinceDate:pressed] / kHoldDuration);
  SetVeils(0, g_released_level * kDrainDuration);
  // Brings back any windows a quit had already faded out.
  SetWindowsAlpha(1);
  return false;
}

void CancelConfirmQuit() {
  g_released_level = 0;
  // Lifted while they're out of sight.
  SetVeils(0, 0);
  SetWindowsAlpha(1);
}

void WaitForDownloadsBeforeQuitting(const std::vector<Profile*>& profiles) {
  // Quitting again while waiting leaves the wait as it is.
  static base::NoDestructor<base::WeakPtr<DownloadsWait>> wait;
  if (*wait || profiles.empty()) {
    return;
  }
  BrowserWindowInterface* browser =
      GetLastActiveBrowserWindowInterfaceWithAnyProfile();
  if (!browser) {
    auto profile = std::ranges::find_if(profiles, [](Profile* profile) {
      return GetBrowserWindowCreationStatusForProfile(*profile) ==
             BrowserWindowInterface::CreationStatus::kOk;
    });
    if (profile == profiles.end()) {
      CancelConfirmQuit();
      return;
    }
    browser = CreateBrowserWindow(
        BrowserWindowCreateParams(**profile, /*from_user_gesture=*/true));
    browser->GetWindow()->Show();
  }
  *wait = DownloadsWait::Start(DownloadsWait::Reason::kQuit, profiles,
                               browser->GetWindow()->GetNativeWindow(),
                               base::BindOnce([](bool proceed) {
                                 if (proceed) {
                                   chrome_browser_application_mac::Terminate();
                                 } else {
                                   CancelConfirmQuit();
                                 }
                               }));
}

NSString* QuitKeyCommandString() {
  NSMenuItem* item = QuitMenuItem();
  ui::Accelerator accelerator(
      ui::KeyboardCodeFromCharCode([item.keyEquivalent characterAtIndex:0]),
      ui::EventFlagsFromModifiers(item.keyEquivalentModifierMask));
  return base::SysUTF16ToNSString(accelerator.GetShortcutText());
}

}  // namespace fiber
