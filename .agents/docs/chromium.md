# Chromium

How Fiber changes Chromium. Moving to a new release is the `upgrade-chromium` skill.

## Patches

- Edits to Chromium live in `patches/chromium/`, one patch per file, named for its path in `chromium/src`; files in the nested `third_party/ffmpeg` and `third_party/devtools-frontend/src` repositories too. `make patches` regenerates them from the tree, and every build first applies what changed in them, never overwriting an edit not yet in a patch. A `.patch` isn't edited by hand: changing a line inside a hunk breaks it.
- New code goes in `core/`, never in new files in Chromium's tree.
- Each change is marked `// Fiber:` (`# Fiber:` in GN) and has no logic of its own. It's a hook that calls into `fiber::` (`core/browser/hooks/`), a cut that removes a registration, source or pak so the linker drops it, or a relaxation of an assumption in Chrome's views code. One that isn't about the Mac itself is for both platforms (`BUILDFLAG(IS_MAC) || BUILDFLAG(IS_LINUX)`).
- A hook's header names the Chromium function that calls it; the call is in the patch named for that function's file.

## Replacing a surface

- Hook where Chrome decides what exists, such as the factory for a views UI or the WebUI registration for a page, and return Fiber's implementation. Then cut Chrome's (its registration, the fall-through, its resources in `chrome_paks.gni`) and confirm with `make size` that the linker dropped it.
- Chrome's own Cocoa pieces, the app delegate and the main menu, stay Chrome's, and Fiber hooks them.
- Commands whose UI Fiber doesn't have are disabled for Fiber windows in Chrome's command controller (`hooks/commands.cc`), so however one comes (the menu, the palette, an extension) it never reaches views.
- For non-views UI, upstream's experimental `WebUIBrowserWindow` (`chrome/browser/ui/webui_browser/`) is the reference, and its `IsWebUIBrowserEnabled()` checks mark the code in Chrome that assumes views.

## Defaults

Fiber's defaults differ from Chrome's through `hooks/feature_overrides.cc`, `hooks/profile_pref_defaults.cc` and `hooks/local_state_pref_defaults.cc`, with the field trial testing config off (`core/build/args_shared.gni`). The aim is no requests to Google the user didn't ask for, and no way into what Fiber doesn't have. Native messaging hosts are found in Chrome's folders as well as Fiber's, since apps register them only with browsers they know (`hooks/native_messaging.cc`).

## Chrome's pages

Chrome's in-tab pages stay, but read as Fiber's.

- `url_formatter` shows `chrome://` as `fiber://` and reads `fiber://` back, so Chrome and extensions only ever see `chrome://` (`core/branding/url_scheme.h`).
- Chrome's product logos are Fiber's mark (`hooks/resource_bundle_delegate.cc`). A page loads `chrome://resources` from the renderer's own copy, so its logos point at `chrome://theme`'s, which the browser serves.
- Their favicons are ones Fiber picks, which its UI draws in the text's color (`hooks/web_ui_favicons.cc`, `icons.rs`).
- With no updater, the About page says nothing about updates.

## Where there's no replacement

- **Chrome's UI, kept:** DevTools windows (for what can't dock, like workers and extensions), web app and picture-in-picture windows. Docked DevTools can't move into a window: a page views has shown never draws in a Fiber window again (`RenderWidgetHostViewMac::SetParentUiLayer()`).
- **Refused:** passkeys, security keys and Sign in with Google (FedCM) fail; screen sharing and extensions' screen capture are refused; a site asking for a USB, HID, serial or Bluetooth device, or to choose a saved password, gets none; quiet permission requests are ignored (`hooks/permission_prompt.h`, `hooks/webauthn_dialog.h`, and patches in Chrome's views code).
- **Off:** installing a page as an app; save and fill on card forms; Task Manager; tab groups; Chrome's ways into a split; side panels; the profile picker at startup; the sharing hub; Payment Request, digital credentials, Cast and the Presentation API; the email verification protocol and WebAuthn's ambient sign-in; Gemini in Chrome (Glic), contextual tasks and the Lens results that go to them, sharing saved passwords with Gemini, Google Wallet's offers, and extensions' `chrome.sidebar`. Most are off in `hooks/feature_overrides.cc`, with much of their code cut by patches.
- **Unanswered or not shown:** offers to save an address, card or IBAN, or to ask for Touch ID before filling a card (`hooks/autofill_prompts.h`); the certificate viewer; the notice that sites can sign the user in on their own, without which none does; the hung page dialog, Safety Tips and the low storage notice; infobars, Chrome's or an extension's.
- **Missing:** extensions' keyboard shortcuts, site access requests, disabled-extension alert and side panels; the context menu's autofill and password items, and opening links in other profiles or web apps; the bubble saying Escape exits full screen; profile themes (windows follow the system's appearance).
- **Still calling home:** the component updater, push messaging, autofill crowdsourcing, Google account checks, and the on-device models built-in AI downloads when a page first uses one of its APIs.
