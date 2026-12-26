#include "fiber/browser/context_menu/page_menu_items.h"

#include "base/containers/fixed_flat_map.h"
#include "build/build_config.h"
#include "chrome/app/chrome_command_ids.h"
#include "chrome/browser/devtools/devtools_window.h"
#include "chrome/browser/extensions/context_menu_matcher.h"
#include "components/renderer_context_menu/render_view_context_menu_base.h"
#include "fiber/browser/window/fiber_browser_window.h"

#if BUILDFLAG(IS_MAC)
#include "ui/menus/cocoa/text_services_context_menu.h"
#endif

namespace fiber {

namespace {

// macOS's Speech and Writing Direction submenus, and their items.
bool IsTextServicesCommand(int command_id) {
#if BUILDFLAG(IS_MAC)
  return command_id >= ui::TextServicesContextMenu::kSpeechMenu &&
         command_id <= ui::TextServicesContextMenu::kWritingDirectionRtl;
#else
  return false;
#endif
}

// The items Fiber shows of Chrome's, and each one's symbol (empty for none).
// Chrome's others duplicate the window's controls or are Google services; new
// ones stay out until listed. macOS 27 doesn't draw images in context menus.
// TODO: autofill, passwords, and opening links in other profiles or web apps.
constexpr auto kShownCommands = base::MakeFixedFlatMap<int, std::string_view>({
    // A link.
    {IDC_CONTENT_CONTEXT_OPENLINKNEWTAB, "plus.square.on.square"},
    {IDC_CONTENT_CONTEXT_OPENLINKNEWWINDOW, "macwindow.badge.plus"},
    {IDC_CONTENT_CONTEXT_OPENLINKOFFTHERECORD, "mustache"},
    {IDC_CONTENT_CONTEXT_COPYLINKLOCATION, "link"},
    {IDC_CONTENT_CONTEXT_SAVELINKAS, "square.and.arrow.down"},
    // An image or canvas.
    {IDC_CONTENT_CONTEXT_LOAD_IMAGE, "photo"},
    {IDC_CONTENT_CONTEXT_OPENIMAGENEWTAB, "plus.square.on.square"},
    {IDC_CONTENT_CONTEXT_SAVEIMAGEAS, "square.and.arrow.down"},
    {IDC_CONTENT_CONTEXT_COPYIMAGE, "doc.on.doc"},
    {IDC_CONTENT_CONTEXT_COPYIMAGELOCATION, "link"},
    // Video or audio.
    {IDC_CONTENT_CONTEXT_LOOP, "repeat"},
    {IDC_CONTENT_CONTEXT_CONTROLS, "slider.horizontal.below.rectangle"},
    {IDC_CONTENT_CONTEXT_PICTUREINPICTURE, "pip.enter"},
    {IDC_CONTENT_CONTEXT_OPENAVNEWTAB, "plus.square.on.square"},
    {IDC_CONTENT_CONTEXT_SAVEAVAS, "square.and.arrow.down"},
    {IDC_CONTENT_CONTEXT_COPYAVLOCATION, "link"},
    // The video's current frame; a submenu of these in some layouts.
    {IDC_CONTENT_CONTEXT_VIDEO_FRAME, ""},
    {IDC_CONTENT_CONTEXT_COPYVIDEOFRAME, "doc.on.doc"},
    {IDC_CONTENT_CONTEXT_SAVEVIDEOFRAMEAS, "square.and.arrow.down"},
    // A plugin (a PDF).
    {IDC_CONTENT_CONTEXT_SAVEPLUGINAS, "square.and.arrow.down"},
    {IDC_CONTENT_CONTEXT_ROTATECW, "rotate.right"},
    {IDC_CONTENT_CONTEXT_ROTATECCW, "rotate.left"},
    // Selected text.
    {IDC_CONTENT_CONTEXT_COPY, "doc.on.doc"},
    {IDC_CONTENT_CONTEXT_COPYLINKTOTEXT, "link"},
    {IDC_CONTENT_CONTEXT_RESHARELINKTOTEXT, "link"},
    {IDC_CONTENT_CONTEXT_REMOVELINKTOTEXT, ""},
    {IDC_CONTENT_CONTEXT_SEARCHWEBFOR, "magnifyingglass"},
    {IDC_CONTENT_CONTEXT_GOTOURL, "globe"},
    {IDC_CONTENT_CONTEXT_LOOK_UP, "character.book.closed"},
    // Text being edited. Spelling suggestions are a range; see IsInPageMenu().
    {IDC_CONTENT_CONTEXT_NO_SPELLING_SUGGESTIONS, ""},
    {IDC_SPELLCHECK_ADD_TO_DICTIONARY, ""},
    {IDC_SPELLCHECK_REMOVE_FROM_DICTIONARY, ""},
    {IDC_CONTENT_CONTEXT_EMOJI, "face.smiling"},
    {IDC_CONTENT_CONTEXT_UNDO, "arrow.uturn.backward"},
    {IDC_CONTENT_CONTEXT_REDO, "arrow.uturn.forward"},
    {IDC_CONTENT_CONTEXT_CUT, "scissors"},
    {IDC_CONTENT_CONTEXT_PASTE, "doc.on.clipboard"},
    {IDC_CONTENT_CONTEXT_PASTE_AND_MATCH_STYLE, ""},
    {IDC_CONTENT_CONTEXT_SELECTALL, "selection.pin.in.out"},
    // A page that's fullscreen.
    {IDC_CONTENT_CONTEXT_EXIT_FULLSCREEN, "arrow.down.right.and.arrow.up.left"},
    // Developer tools.
    {IDC_VIEW_SOURCE, "chevron.left.forwardslash.chevron.right"},
    {IDC_CONTENT_CONTEXT_VIEWFRAMESOURCE,
     "chevron.left.forwardslash.chevron.right"},
    {IDC_CONTENT_CONTEXT_INSPECTELEMENT, "hammer"},
    {IDC_CONTENT_CONTEXT_INSPECTBACKGROUNDPAGE, "hammer"},
});

}  // namespace

bool HasPageMenu(content::WebContents* web_contents) {
  // DevTools' menus are mostly its own items, which Fiber's leaves out.
  return FiberBrowserWindow::FromWebContents(web_contents) &&
         !DevToolsWindow::IsDevToolsWindow(web_contents);
}

bool IsInPageMenu(int command_id) {
  return kShownCommands.contains(command_id) ||
         // What the page adds (a plugin, for example) and what extensions add.
         RenderViewContextMenuBase::IsContentCustomCommandId(command_id) ||
         extensions::ContextMenuMatcher::IsExtensionsCustomCommandId(
             command_id) ||
         // Spelling suggestions.
         (command_id >= IDC_SPELLCHECK_SUGGESTION_0 &&
          command_id < IDC_SPELLCHECK_LANGUAGES_FIRST) ||
         IsTextServicesCommand(command_id);
}

std::string_view PageMenuSymbol(int command_id) {
  auto item = kShownCommands.find(command_id);
  return item != kShownCommands.end() ? item->second : std::string_view();
}

}  // namespace fiber
