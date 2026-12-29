#ifndef FIBER_BROWSER_SESSIONS_PREVIOUS_SESSIONS_MENU_H_
#define FIBER_BROWSER_SESSIONS_PREVIOUS_SESSIONS_MENU_H_

@class NSMenu;

namespace fiber {

// HistoryMenuBridge shows or hides the History menu's items by tag; this one
// is apart from its own (HistoryMenuBridge::Tags).
inline constexpr int kPreviousSessionsMenuTag = 500;

// Adds History › Previous Sessions, above Show Full History: the previous
// sessions of the profile last used (see PreviousSessions), which it fills as
// it opens, each reopening its windows.
void InstallPreviousSessionsMenu(NSMenu* history_menu);

}  // namespace fiber

#endif  // FIBER_BROWSER_SESSIONS_PREVIOUS_SESSIONS_MENU_H_
