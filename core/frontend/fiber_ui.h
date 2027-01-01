#ifndef FIBER_UI_H_
#define FIBER_UI_H_

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct FiberUi FiberUi;

typedef struct {
  float x, y, width, height, radius, opacity;
} FiberUiPanel;

typedef struct {
  float x, y, width, height;
} FiberUiRect;

typedef struct {
  FiberUiRect rect;
  float radius;
  float opacity;
} FiberUiShade;

// What came of asking for a frame.
typedef enum {
  // The UI is as it was last drawn.
  FIBER_UI_SAME,
  // It isn't, but there's nothing to draw into yet.
  FIBER_UI_WAITS,
  // Either of those, but the pages have moved.
  FIBER_UI_MOVED,
  FIBER_UI_DREW,
} FiberUiFrame;

// Everything is called on the thread that made the UI, and lengths are in DIPs.
// Strings are UTF-8, and those passed in are copied.

// `changed` is called once there's something for fiber_ui_frame() to draw, from
// within any function but that, and `wake`, on any thread, once there is for
// fiber_ui_run_tasks() to run. Returns null without a GPU to draw with.
#ifdef __APPLE__
// Draws into `layer`, a CAMetalLayer.
FiberUi* fiber_ui_new(float width, float height, float scale, void* layer,
                      void (*changed)(void*), void (*wake)(void*), void* data);
// Draws the UI if it has changed, and shows it as the current CATransaction
// commits, if the layer presents with those. It doesn't wait for the GPU, which
// the window server does. `ahead` is how many seconds it is until the display
// shows it, which what moves goes by: by when it's drawn, it would go unevenly.
FiberUiFrame fiber_ui_frame(FiberUi*, double ahead);
// Whether the pages move without anything that the UI draws going with them, so
// that they needn't wait for the GPU to have drawn that.
bool fiber_ui_moves_apart(FiberUi*);
// Gives back the layer's memory until the next frame.
void fiber_ui_clear(FiberUi*);
#else
// The GPU, by PCI IDs, has to be the one that shows the buffers; 0 is any.
FiberUi* fiber_ui_new(float width, float height, float scale,
                      uint32_t gpu_vendor, uint32_t gpu_device,
                      void (*changed)(void*), void (*wake)(void*), void* data);
// A dmabuf.
typedef struct {
  int fd;
  uint32_t stride, offset;
  uint64_t modifier;
} FiberUiBuffer;
// Makes a BGRA buffer the size of the window, in pixels, to draw into. The caller
// owns the `fd`.
bool fiber_ui_add_buffer(FiberUi*, FiberUiBuffer* buffer);
// Draws the UI into the buffer if it has changed, and waits for the GPU.
// `buffer` counts from 0 in the order they were added. `ahead` is how many
// seconds it is until the display shows it, which what moves goes by: by when
// it's drawn, it would go unevenly.
FiberUiFrame fiber_ui_frame(FiberUi*, size_t buffer, double ahead);
#endif
// `wake` can still be called after this.
void fiber_ui_free(FiberUi*);
void fiber_ui_run_tasks(FiberUi*);

// Whether what it draws with is gone, as after a driver's reset. It gets another
// in fiber_ui_set_size().
bool fiber_ui_has_lost_gpu(FiberUi*);
// It forgets the buffers, which are the old size.
void fiber_ui_set_size(FiberUi*, float width, float height, float scale);
void fiber_ui_set_reduced_motion(FiberUi*, bool reduced);
// The desktop's accent color, 0xRRGGBB, for every UI. It's blue until then.
void fiber_ui_set_accent(FiberUi*, uint32_t rgb);
// Writes up to `capacity` of the panels the page is blurred under, as they were
// last drawn, and returns how many it wrote.
size_t fiber_ui_panels(FiberUi*, FiberUiPanel* panels, size_t capacity);
// Likewise the black that goes over the page, on the Mac, where it's under glass
// that isn't the UI's to draw.
size_t fiber_ui_shades(FiberUi*, FiberUiShade* shades, size_t capacity);

// These return whether the UI used the event. If not, it's the page's.
// `kind` is 0 for a move, 1 for a press and 2 for a release, or 3 and 4 for the
// right button's.
bool fiber_ui_mouse(FiberUi*, int kind, float x, float y, bool shift);
// `command` is the shortcuts' modifier: Command on the Mac, and otherwise
// Control. `text` is what the key types, or null.
bool fiber_ui_key(FiberUi*, const char* key, const char* text, bool command,
                  bool shift, bool alt);
// `dx` and `dy` are above 0 toward the left and the top. `phase` is 0 for a
// wheel, or for fingers 1 as they start, 2 as they move and 3 as they lift.
void fiber_ui_scroll(FiberUi*,
                     float x,
                     float y,
                     float dx,
                     float dy,
                     int phase);
void fiber_ui_set_alt(FiberUi*, bool held);

// An input method's text, for the focused text field. The selection is in UTF-16
// units of `text`.
void fiber_ui_compose(FiberUi*, const char* text, size_t selection_start,
                      size_t selection_end);
void fiber_ui_commit(FiberUi*, const char* text);
// The focused text field's text, or an empty one, and the selection in it, in
// UTF-16 units. It's valid until the next call that returns text.
const char* fiber_ui_typed_text(FiberUi*, size_t* start, size_t* end);
void fiber_ui_select(FiberUi*, size_t start, size_t end);
// Where an input method's popup goes, if a text field is focused.
bool fiber_ui_caret(FiberUi*, FiberUiPanel* caret);

// What screen readers are told of the UI.
typedef enum {
  FIBER_UI_ROLE_TEXT,
  FIBER_UI_ROLE_BUTTON,
  FIBER_UI_ROLE_FIELD,
  FIBER_UI_ROLE_PASSWORD,
  FIBER_UI_ROLE_LIST,
  FIBER_UI_ROLE_OPTION,
  FIBER_UI_ROLE_DIALOG,
  FIBER_UI_ROLE_MENU,
  FIBER_UI_ROLE_MENU_ITEM,
  FIBER_UI_ROLE_MENU_CHECK,
  FIBER_UI_ROLE_GROUP,
  // Read out as it comes, and as its name changes.
  FIBER_UI_ROLE_STATUS,
  FIBER_UI_ROLE_CHECKBOX,
} FiberUiRole;

typedef struct {
  // Its own for as long as it's there.
  uint64_t id;
  // An earlier one's index, or -1.
  int parent;
  FiberUiRole role;
  // `value` is what's in a field, but for a password.
  const char *name, *value;
  FiberUiPanel rect;
  // In UTF-16 units, or -1. It's reversed if it starts after its end.
  int selection_start, selection_end;
  bool selected, checked;
  // Has the keyboard, if the UI does.
  bool focused;
} FiberUiNode;

// Returns how many there are, which stay until it's next called.
size_t fiber_ui_nodes(FiberUi*, const FiberUiNode** nodes);
// Clicks the one that had the ID then, if one did.
void fiber_ui_press_node(FiberUi*, uint64_t id, bool is_right_button);

enum {
  FIBER_UI_SHOW_NOTHING,
  FIBER_UI_SHOW_OMNIBAR,
  FIBER_UI_SHOW_TABS,
  FIBER_UI_SHOW_PROFILES,
  FIBER_UI_SHOW_PALETTE,
};

// What covers the window, in place of what did.
void fiber_ui_show(FiberUi*, int what);

// What goes over the page, all of which can come many times a second. Whether
// anything shows is for once there's nothing more to draw.
bool fiber_ui_shows_anything(FiberUi*);
// Where the active tab's page is, and its corners' radius.
void fiber_ui_set_page(FiberUi*, float x, float y, float width, float height,
                       float radius);
// A bar across the window's top, over where the page is rather than on it, with
// the page's address: its host, whose end always shows, and the `rest`, after
// what's wrong with the connection, or an empty string. It starts `start` in, by
// the window's controls. Without one, `height` is 0.
void fiber_ui_set_address_bar(FiberUi*, float height, float start,
                              const char* host, const char* rest,
                              const char* warning);
void fiber_ui_set_loading(FiberUi*, bool loading, float progress);
// A link's URL, or how a load is going. It goes a moment after it's empty, and at
// once if it's null.
void fiber_ui_set_status(FiberUi*, const char* text);
// Where the pointer is over the page, for the status to keep out of its way.
void fiber_ui_point_at_page(FiberUi*, float x, float y);

// The omnibox. The panel shows what it's given, and leaves it to
// fiber_ui_take_event()'s caller to say what changes. Ranges are in UTF-16
// units, and a selection that starts after its end is reversed.
typedef struct {
  uint32_t start, end;
  // Bits: 1 a URL, 2 what matched, 4 dim.
  uint32_t style;
} FiberUiTextRun;

typedef struct {
  // SuggestionKind in omnibox_ui.h.
  int kind;
  const char *contents, *detail, *header, *keyword;
  const FiberUiTextRun* contents_runs;
  size_t contents_run_count;
  const FiberUiTextRun* detail_runs;
  size_t detail_run_count;
  // What else it can do, like switch to its tab.
  const char* const* actions;
  size_t action_count;
  // Square BGRA pixels, not premultiplied. Its size is 0 for none.
  const uint8_t* favicon;
  uint32_t favicon_size;
  // Whether it can be taken out of the history.
  bool removable;
  bool hidden;
} FiberUiSuggestion;

// The parts of a suggestion, the last of which is the first of its actions.
enum {
  FIBER_UI_ROW,
  FIBER_UI_KEYWORD,
  FIBER_UI_REMOVE,
  FIBER_UI_ACTION,
};

void fiber_ui_set_text(FiberUi*, const char* text, size_t selection_start,
                       size_t selection_end);
void fiber_ui_set_keyword(FiberUi*, const char* label);
void fiber_ui_set_suggestions(FiberUi*, const FiberUiSuggestion* suggestions,
                              size_t count);
// `index` is -1 for none.
void fiber_ui_set_selected(FiberUi*, int index, int part);

// The tab overlay, which shows what it's given like the omnibox. Icons are as in
// FiberUiSuggestion.
typedef struct {
  int32_t id;
  const char *title, *origin, *path;
  const uint8_t* favicon;
  uint32_t favicon_size;
  bool loading;
  // When it was last active, in seconds since 1970.
  double last_used;
} FiberUiTab;

// A pin, or a page on a shelf.
typedef struct {
  const char *id, *title, *url;
  const uint8_t* favicon;
  uint32_t favicon_size;
  // 0 if it isn't open.
  int32_t tab;
  bool loading, at_pinned_url;
} FiberUiPin;

typedef struct {
  const char *id, *name;
  const FiberUiPin* pages;
  size_t page_count;
} FiberUiShelf;

// With the pins' and shelves' own, which the window's list leaves out: set those
// first.
void fiber_ui_set_tabs(FiberUi*, const FiberUiTab* tabs, size_t count,
                       int32_t active);
// The split's tabs, or 0 for none.
void fiber_ui_set_split(FiberUi*, int32_t left, int32_t right);
void fiber_ui_set_pins(FiberUi*, const FiberUiPin* pins, size_t count);
// Only for a window that has pins, which can have shelves too.
void fiber_ui_set_shelves(FiberUi*, const FiberUiShelf* shelves, size_t count);
void fiber_ui_set_incognito(FiberUi*, bool incognito);

enum {
  // Or paused.
  FIBER_UI_IN_PROGRESS,
  // Held until the user keeps it or deletes it.
  FIBER_UI_NEEDS_REVIEW,
  FIBER_UI_COMPLETE,
  FIBER_UI_FAILED,
  FIBER_UI_CANCELLED,
};

typedef struct {
  const char *id, *name;
  // What Chrome says of one that failed, why one needs review, and the site it's
  // from.
  const char *status_text, *warning, *origin;
  int status;
  uint64_t received;
  // 0 while it isn't known.
  uint64_t total;
  // Below 0 while it isn't known.
  double seconds_left;
  bool paused, can_resume, can_retry, can_keep;
  // It finished, but its file has gone since.
  bool missing;
  // The file's own, as a favicon's. Its size is 0 for the UI to draw one.
  const uint8_t* icon;
  uint32_t icon_size;
} FiberUiDownload;

// Shown with the tabs, in this order.
void fiber_ui_set_downloads(FiberUi*, const FiberUiDownload* downloads,
                            size_t count);
// For the prompt that lists some, which needn't be the window's.
void fiber_ui_set_prompt_downloads(FiberUi*, const FiberUiDownload* downloads,
                                   size_t count);
// Opens the list of them, while the tabs are open.
void fiber_ui_show_downloads(FiberUi*);

// Has what the tabs need to be drawn loaded, before they open.
void fiber_ui_get_tabs_ready(FiberUi*);
// With the tabs open, goes through the ones used lately while a key is held:
// `by` on from the first of `recent`, the active one. They only show if it isn't
// just tapped. Letting go selects the one it's at.
void fiber_ui_hold_tabs(FiberUi*, const int32_t* recent, size_t count, int by);
void fiber_ui_step_held_tabs(FiberUi*, int by);
void fiber_ui_let_go_of_tabs(FiberUi*);
// The user is done with the tabs, as the shortcut that opened them says: goes to
// what's selected, or if nothing is, only closes them.
void fiber_ui_finish_tabs(FiberUi*);

enum {
  FIBER_UI_GENERAL,
  FIBER_UI_LOCATION,
  FIBER_UI_CAMERA,
  FIBER_UI_MICROPHONE,
  FIBER_UI_NOTIFICATIONS,
  FIBER_UI_CLIPBOARD,
  FIBER_UI_FILES,
  FIBER_UI_DOWNLOADS,
  FIBER_UI_OPEN_APP,
  FIBER_UI_SIGN_IN,
  FIBER_UI_LEAVE,
  FIBER_UI_EXTENSION,
  FIBER_UI_LOCAL_NETWORK,
  FIBER_UI_MIDI,
  FIBER_UI_WINDOWS,
  FIBER_UI_STORAGE_ACCESS,
  FIBER_UI_KEYBOARD_LOCK,
  FIBER_UI_POINTER_LOCK,
  FIBER_UI_SPATIAL,
  FIBER_UI_RESTORE,
};

enum {
  // Enter presses it.
  FIBER_UI_DEFAULT_BUTTON,
  // Only a click presses it, once the prompt has been up a moment.
  FIBER_UI_CONFIRM_BUTTON,
  // Escape presses it.
  FIBER_UI_CANCEL_BUTTON,
  FIBER_UI_OTHER_BUTTON,
};

typedef struct {
  const char *text, *detail;
} FiberUiListItem;

typedef struct {
  const char *placeholder, *text;
  bool password;
} FiberUiField;

typedef struct {
  int id;
  const char* title;
  int role;
} FiberUiButton;

// What the browser asks, as PromptContent in prompt_content.h.
typedef struct {
  int topic;
  // As in FiberUiSuggestion.
  const uint8_t* icon;
  uint32_t icon_size;
  const char *eyebrow, *title, *message, *list_heading;
  const FiberUiListItem* items;
  size_t item_count;
  const FiberUiListItem* choices;
  size_t choice_count;
  const FiberUiField* fields;
  size_t field_count;
  const char* checkbox;
  bool lists_downloads;
  const FiberUiButton* buttons;
  size_t button_count;
} FiberUiPrompt;

// Shows one, called `id`, while `tab` is active, or the window's own for 0, in
// place of any other of the tab's or the window's. It stays, for its fields to be
// read, until it's closed.
void fiber_ui_show_prompt(FiberUi*, int32_t id, int32_t tab,
                          const FiberUiPrompt* prompt);
void fiber_ui_close_prompt(FiberUi*, int32_t id);
// The one over the page that hasn't been answered, or 0. None is while
// something covers the window (fiber_ui_show()).
int32_t fiber_ui_shown_prompt(FiberUi*);
// What's in one of its text fields, until the next call.
const char* fiber_ui_prompt_field(FiberUi*, int32_t id, size_t field);
// Which of its choices is chosen, or -1 if it has none.
int fiber_ui_prompt_choice(FiberUi*, int32_t id);
bool fiber_ui_prompt_checked(FiberUi*, int32_t id);
void fiber_ui_set_active_tab(FiberUi*, int32_t tab);

// The find bar. It finds nothing itself, and shows what it's given.
void fiber_ui_show_find(FiberUi*, bool shown);
// It has the keyboard, once the UI does.
void fiber_ui_focus_find(FiberUi*, bool select_all);
// Whether its field has the keyboard.
bool fiber_ui_finds(FiberUi*);
// The selection is as in fiber_ui_set_text().
void fiber_ui_set_find_text(FiberUi*, const char* text, size_t selection_start,
                            size_t selection_end);
// `count` is -1 until they're counted, and `active` is which one it's at, from 1,
// or 0.
void fiber_ui_set_matches(FiberUi*, int count, int active);

typedef struct FiberUiMenuItem {
  // Below 0 for a separator, which has nothing else.
  int id;
  const char* title;
  bool enabled, checked;
  // A submenu's.
  const struct FiberUiMenuItem* items;
  size_t item_count;
} FiberUiMenuItem;

// A menu at a point in the window. While it's open, the pointer and the keyboard
// are the UI's.
void fiber_ui_show_menu(FiberUi*, float x, float y,
                        const FiberUiMenuItem* items, size_t count);
void fiber_ui_update_menu_item(FiberUi*, int id, const char* title,
                               bool enabled, bool hidden);
void fiber_ui_close_menu(FiberUi*);

enum {
  // The window went to its tab, or another.
  FIBER_UI_AT_ONCE,
  FIBER_UI_OPENED,
  // Into a tab of its own.
  FIBER_UI_EXPANDED,
  FIBER_UI_CLOSED,
};

// The peek on show, by its tab, or 0 for none, and how that came to be. `page` is
// where the page it's over is, and `card` where it is.
void fiber_ui_set_peek(FiberUi*, int32_t tab, int how, FiberUiRect page,
                       FiberUiRect card);
// What the peek's page looks like, before it closes: BGRA pixels, or none.
void fiber_ui_set_peek_snapshot(FiberUi*, const uint8_t* pixels, uint32_t width,
                                uint32_t height);
// Where the page in front goes, and how much to cover the one behind it, from 0
// to 1, as they were last drawn. Returns false for just where they are.
bool fiber_ui_peek(FiberUi*, FiberUiPanel* card, float* cover);

// The fingers on a touchpad, wherever they are: how far right they scrolled, and
// that they lifted.
void fiber_ui_fingers_moved(FiberUi*, float x);
void fiber_ui_fingers_lifted(FiberUi*);
typedef struct {
  const uint8_t* data;
  size_t size;
} FiberUiBytes;
// What a page looks like.
typedef struct {
  // JPEGs of it from its top down, each `strip_height` pixels high but the last,
  // of `pixel_height`.
  const FiberUiBytes* strips;
  size_t strip_count;
  uint32_t strip_height, pixel_height;
  // BGRA pixels of a blur of it, for until those can be drawn.
  const uint8_t* blur;
  uint32_t blur_width, blur_height;
  // The page's size, in points.
  float width, height;
} FiberUiSwipePage;
// The pages before and after this one, which a swipe could go to next, or null.
// They're soon ready to be drawn, on threads of the UI's.
void fiber_ui_set_swipe_pages(FiberUi*, const FiberUiSwipePage* before,
                              const FiberUiSwipePage* after);
// What they're doing is a swipe to one of those. FIBER_UI_SWIPED says what comes
// of it. Returns false if they've lifted already.
bool fiber_ui_begin_swipe(FiberUi*, bool back);
// The page it went to shows, which the picture is over until then. One that
// hasn't landed goes at once.
void fiber_ui_end_swipe(FiberUi*);
// How far right the page that's left goes, as it was last drawn. Returns false
// for just where it is.
bool fiber_ui_swipe(FiberUi*, float* offset);

// How the window came to show another page.
enum {
  FIBER_UI_SWITCHED,
  FIBER_UI_CLOSED_PAGE,
  FIBER_UI_REOPENED,
  FIBER_UI_OPENED_NEW_TAB,
  // Back from one that nothing was opened in, which falls away.
  FIBER_UI_DROPPED_NEW_TAB,
};

// The pages in `area` took the place of others, which are up the column if these
// came from further `down` it. `left_from` is what fiber_ui_set_new_tab_from() had
// for those. `pin` and `left_pin` are which of the pins they're of, or -1: from
// one to another they go the way that it is.
void fiber_ui_move_column(FiberUi*,
                          int how,
                          bool down,
                          FiberUiRect area,
                          int32_t left_from,
                          int pin,
                          int left_pin);
// The tab that the active one goes back to, if that's an empty new tab, which has
// the edge of its page at the top. 0 for none.
void fiber_ui_set_new_tab_from(FiberUi*, int32_t tab);
// They're where they belong at once.
void fiber_ui_stop_column(FiberUi*);
// Where all of the area with the pages that came goes, and with those that were
// left, over it, as they were last drawn. The latter is empty if they aren't to
// show. Returns false once they're where they belong.
bool fiber_ui_column(FiberUi*, FiberUiPanel* front, FiberUiPanel* left);

// Where the page's card was last drawn as the window steps back from it, and that
// of the tab FIBER_UI_SHOW_PAGE asked for, with an opacity of 0 for out of sight.
// Each is where all of the window goes, whatever part of it the page has, and a
// split's right page goes by `split` instead of its tab's, as it stays beside
// whichever card is in the middle. Returns false if the window isn't back from
// its page.
bool fiber_ui_back(FiberUi*,
                   FiberUiPanel* active,
                   FiberUiPanel* shown,
                   FiberUiPanel* split);

// What the browser draws of a page that isn't there, or over one that is.
typedef struct {
  // What it's of, which is the same for as long as it's there: "closed" for the
  // page that did, or as the rows of the tabs have it. Until the next call.
  const char* key;
  // Or 0 if it's of no tab.
  int32_t tab;
  FiberUiPanel place;
  // How much there is of the page's picture, of black over it, of a white edge
  // around it and of its shadow, from 0 to 1.
  float picture, dimming, edge, shadow;
  // Under the pages rather than over them.
  bool behind;
} FiberUiCard;

// Writes up to `capacity` of them, from the back to the front, and returns how
// many. They move with the pages.
size_t fiber_ui_cards(FiberUi*, FiberUiCard* cards, size_t capacity);
// Then, the tab whose page is behind them all, or -1 for one that isn't open, or 0
// for the one that was.
int32_t fiber_ui_backdrop(FiberUi*);
// How wide a page's card is, of the window's width.
float fiber_ui_card_share(FiberUi*);
// Writes up to `capacity` of the tabs whose pictures are to be ready, the likeliest
// to show first, and returns how many. The first `in_sight` are of cards that show
// now, or would with another key.
size_t fiber_ui_near_tabs(FiberUi*,
                          int32_t* tabs,
                          size_t capacity,
                          size_t* in_sight);
// The tab that was active still shows, as the one that FIBER_UI_SHOW_PAGE asked
// for does.
void fiber_ui_keep_page(FiberUi*, int32_t tab);
// The tab's page is in the window and has drawn, so it needs no picture.
void fiber_ui_set_page_drawn(FiberUi*, int32_t tab);

typedef struct {
  int32_t lower, peek;
} FiberUiPeek;

// The window's peeks. Each and the tab it's over are one in the list of tabs: set
// these before the tabs.
void fiber_ui_set_peeks(FiberUi*, const FiberUiPeek* peeks, size_t count);

// As ExtensionState in extensions_ui.h.
typedef struct {
  const char *id, *name, *tooltip;
  // As in FiberUiSuggestion.
  const uint8_t* icon;
  uint32_t icon_size;
  const char* badge;
  // RGBA, or 0 for the defaults.
  uint32_t badge_ink, badge_fill;
  bool enabled, pinned, can_pin;
} FiberUiExtension;

// Shown with the tabs: the pinned ones' buttons, by their IDs in that order, and
// the menu of all of them.
void fiber_ui_set_extensions(FiberUi*, const FiberUiExtension* extensions,
                             size_t count, const char* const* pinned,
                             size_t pinned_count);
// Opens or closes that menu, while the tabs are open.
void fiber_ui_show_extensions(FiberUi*, bool open);
// An extension's popup, for a page that size, or null for none. The UI draws the
// glass around the page, which goes where fiber_ui_popup() says, as it was last
// drawn. That returns false once there's none.
void fiber_ui_set_popup(FiberUi*, const char* extension, float width,
                        float height);
bool fiber_ui_popup(FiberUi*, FiberUiPanel* page);

// A window an extension opened.
typedef struct {
  const char* title;
  // Of its page, for one that isn't the extension's own, or empty.
  const char* site;
  const uint8_t* icon;
  uint32_t icon_size;
  // The page's, as the extension asked.
  float width, height;
} FiberUiExtensionWindow;

// Null takes it away.
void fiber_ui_set_extension_window(FiberUi*,
                                   int32_t id,
                                   const FiberUiExtensionWindow* window);
// Its bubble, with its panel open, in place of any other's, or closed.
void fiber_ui_show_extension_window(FiberUi*, int32_t id, bool open);
// Where its page goes, as last drawn, with an opacity of 0 while the panel isn't
// open. Returns false if there's no such window.
bool fiber_ui_extension_window(FiberUi*, int32_t id, FiberUiPanel* page);

enum { FIBER_UI_CLOSE_WINDOW, FIBER_UI_CLOSE_PEEK };

// That pressing its key again does that, for a moment.
void fiber_ui_say_again(FiberUi*, int action);
bool fiber_ui_says_again(FiberUi*, int action);

// That the page gets the keys Fiber otherwise has, and that Escape, which ends
// that, went down or up.
void fiber_ui_show_passthrough(FiberUi*, bool shown);
void fiber_ui_hold_escape(FiberUi*, bool held);

// That one tab opened from another, for a moment.
void fiber_ui_show_opened_tab(FiberUi*, int32_t tab, int32_t from);
// Whether it's showing any tabs, and so has to have them.
bool fiber_ui_lists_tabs(FiberUi*);

enum {
  FIBER_UI_THE_PAGE,
  FIBER_UI_NEW_TAB,
  FIBER_UI_INCOGNITO,
  FIBER_UI_CRASHED,
};

typedef struct {
  const char *title, *message;
  const char* const* suggestions;
  size_t suggestion_count;
  const char *code, *button, *help;
} FiberUiCrash;

// What shows where the page is. `crash` is for FIBER_UI_CRASHED, and otherwise
// null.
void fiber_ui_set_stand_in(FiberUi*, int kind, const FiberUiCrash* crash);
// Where the gap between a split's pages is, and the one that isn't in front, with
// what shows in place of it. Empty without a split.
void fiber_ui_set_split_sides(FiberUi*, FiberUiRect gap, FiberUiRect other,
                              int stand_in);
// Whether a page is in full screen, with nothing over it but prompts.
void fiber_ui_set_alone(FiberUi*, bool alone);

// Whether any of what's over the page takes the pointer.
bool fiber_ui_has_panel(FiberUi*);

// Whether the UI has the keyboard.
void fiber_ui_set_focused(FiberUi*, bool focused);
// Whether anything in the window does.
void fiber_ui_set_active(FiberUi*, bool active);
// About the text field with the keyboard: whether it's for a password, and what's
// selected in it if it isn't, until the next call.
bool fiber_ui_types_password(FiberUi*);
const char* fiber_ui_selected_text(FiberUi*);

enum { FIBER_UI_ARROW, FIBER_UI_HAND, FIBER_UI_I_BEAM };

// The pointer's, where it was last moved to.
int fiber_ui_cursor(FiberUi*);

enum {
  FIBER_UI_TEXT,
  // `index` is how many suggestions down; more than 1 for a page.
  FIBER_UI_MOVE,
  // `index` is -1 with Shift.
  FIBER_UI_TAB,
  // `index` has the modifiers held.
  FIBER_UI_OPEN,
  // `tab` is the part of the suggestion.
  FIBER_UI_OPEN_AT,
  FIBER_UI_CLEAR_KEYWORD,
  // Whatever covers the window.
  FIBER_UI_CLOSE,
  // A key had nothing to do.
  FIBER_UI_REFUSE,

  // The tab overlay's. `text` is the ID of a pin, a shelf's page or a download,
  // but for the two that say a shelf's name, and `shelf` is a shelf's ID.
  FIBER_UI_SELECT_TAB,
  FIBER_UI_CLOSE_TAB,
  // `index` is the tab it goes before, or 0 to go last.
  FIBER_UI_MOVE_TAB,
  FIBER_UI_PIN_TAB,
  FIBER_UI_OPEN_PIN,
  FIBER_UI_RESET_PIN,
  FIBER_UI_UPDATE_PIN,
  // `index` is its new place among the pins, or its shelf's pages.
  FIBER_UI_MOVE_PIN,
  FIBER_UI_UNPIN,
  FIBER_UI_ADD_SHELF,
  FIBER_UI_RENAME_SHELF,
  FIBER_UI_REMOVE_SHELF,
  FIBER_UI_KEEP_TAB,
  // `shelf` is empty for the window's own tabs.
  FIBER_UI_MOVE_PAGE,
  // `index` is the tab it goes on the right of. A copy is a pin's page, or a
  // shelf's, opened again.
  FIBER_UI_SPLIT_TAB,
  FIBER_UI_SPLIT_COPY,
  FIBER_UI_END_SPLIT,
  FIBER_UI_SWAP_SPLIT,
  FIBER_UI_EDIT_ADDRESS,
  FIBER_UI_OPEN_DOWNLOAD,
  // In its folder.
  FIBER_UI_SHOW_DOWNLOAD,
  FIBER_UI_PAUSE_DOWNLOAD,
  FIBER_UI_RESUME_DOWNLOAD,
  FIBER_UI_CANCEL_DOWNLOAD,
  FIBER_UI_RETRY_DOWNLOAD,
  FIBER_UI_KEEP_DOWNLOAD,
  FIBER_UI_DELETE_DOWNLOAD,
  // Takes it off the list.
  FIBER_UI_REMOVE_DOWNLOAD,
  FIBER_UI_CLEAR_DOWNLOADS,
  // Chrome's page of them.
  FIBER_UI_SHOW_DOWNLOADS,

  // `tab` is the prompt's ID, and `index` the button's, or -1 if it went without
  // an answer.
  FIBER_UI_END_PROMPT,
  // What's in the find bar changed, or for an `index` of 1 or -1, the next match
  // is wanted or the one before.
  FIBER_UI_FIND,
  FIBER_UI_CLOSE_FIND,
  // `index` is the ID of the menu's item. The menu closes too.
  FIBER_UI_CHOOSE,
  FIBER_UI_CLOSE_MENU,
  // What a page that crashed offers: another try, and more about it.
  FIBER_UI_RELOAD_CRASHED,
  FIBER_UI_EXPLAIN_CRASH,
  // Back to the page that the new tab was opened from.
  FIBER_UI_LEAVE_NEW_TAB,

  // `text` is an extension's ID. `index` is whether it was in the menu of them.
  FIBER_UI_RUN_EXTENSION,
  // `index` is whether it's to be pinned.
  FIBER_UI_PIN_EXTENSION,
  // Its own menu, `index` across the window and `tab` down it.
  FIBER_UI_EXTENSION_MENU,
  FIBER_UI_MANAGE_EXTENSIONS,

  // Makes the peek a tab of its own.
  FIBER_UI_EXPAND_PEEK,

  // Takes a suggestion out of the history.
  FIBER_UI_REMOVE_SUGGESTION,

  // `text` is the profile's ID.
  FIBER_UI_SWITCH_PROFILE,
  // Named `text`, with avatar `index`.
  FIBER_UI_CREATE_PROFILE,

  // From the palette: goes to `tab` and finds `text` in its page.
  FIBER_UI_REVEAL_TEXT,
  // `index` is one of FIBER_UI_NEW_TAB_COMMAND on.
  FIBER_UI_RUN_COMMAND,
  // Brings back what's called `text`, showing its page `index`, or -1 for none.
  FIBER_UI_BRING_BACK,

  FIBER_UI_END_PASSTHROUGH,

  // Out of the window, as its file, by the pointer that's down. `text` is its ID.
  FIBER_UI_DRAG_DOWNLOAD,

  // `index` is of what fiber_ui_set_import_sources() gave.
  FIBER_UI_IMPORT_PROFILE,

  // An extension's window, `tab`: its panel opened, for `index` 1, or closed
  // for 0, by the user or for another's, or the user closes it.
  FIBER_UI_OPEN_EXTENSION_WINDOW,
  FIBER_UI_CLOSE_EXTENSION_WINDOW,

  // The swipe landed, for `index` 1, or went back.
  FIBER_UI_SWIPED,

  // `index` is one of FIBER_UI_CUT on, for the focused text field.
  FIBER_UI_EDIT,

  // `tab`'s page is to show, on its card, though the tab isn't to be active.
  FIBER_UI_SHOW_PAGE,
  // As FIBER_UI_SELECT_TAB, but the tabs stay open.
  FIBER_UI_GO_TO_TAB,
};

// The last is the Mac's.
enum {
  FIBER_UI_SHIFT = 1,
  FIBER_UI_CONTROL = 2,
  FIBER_UI_ALT = 4,
  FIBER_UI_COMMAND = 8,
};

enum { FIBER_UI_CUT, FIBER_UI_COPY, FIBER_UI_PASTE, FIBER_UI_SELECT_ALL };

typedef struct FiberUiEvent {
  int kind;
  int index;
  int32_t tab;
  const char *text, *shelf;
  size_t selection_start, selection_end;
  bool composing;
} FiberUiEvent;

typedef struct {
  // As Chrome numbers its default avatars.
  int index;
  const char* label;
  // As a favicon's.
  const uint8_t* pixels;
  uint32_t size;
} FiberUiAvatar;

typedef struct {
  const char* id;
  const char* name;
  int avatar;
  // The profile of the window this is.
  bool current;
} FiberUiProfile;

// The first is for a profile with none of the rest, and all of them are what a
// new one can have. It starts with `chosen`. `making_one` has the switcher open
// where one is made.
void fiber_ui_set_avatars(FiberUi*,
                          const FiberUiAvatar* avatars,
                          size_t count,
                          int chosen,
                          bool making_one);
void fiber_ui_set_profiles(FiberUi*,
                           const FiberUiProfile* profiles,
                           size_t count);

// A profile of another browser's.
typedef struct {
  const char* name;
  // Under it, like its account, or empty.
  const char* detail;
  int avatar;
  // Its account's, as a favicon's, in place of the avatar. Its size is 0 for
  // none.
  const uint8_t* picture;
  uint32_t picture_size;
} FiberUiImportSource;

// `from` names their browsers, like "Chrome".
void fiber_ui_set_import_sources(FiberUi*,
                                 const char* from,
                                 const FiberUiImportSource* sources,
                                 size_t count);
// What an import is doing, or why it failed.
void fiber_ui_set_import_state(FiberUi*, const char* text, bool failed);

// The icon of one of the browser's own pages, like "settings", in one gray, into
// `side` * `side` pixels, not premultiplied. "newtab" is Fiber's mark.
bool fiber_draw_page_icon(const char* host, uint32_t side, uint8_t* rgba);

// What the command palettes of a profile's windows search.
typedef struct FiberIndex FiberIndex;

typedef struct {
  const char* title;
  const char* url;
} FiberUiPage;

// A closed window, or an earlier session.
typedef struct {
  const char* id;
  bool session;
  // When it closed or ended, in seconds since 1970, and as the desktop writes it.
  double date;
  const char* when;
  size_t window_count;
  const FiberUiPage* pages;
  size_t page_count;
} FiberUiRestorable;

FiberIndex* fiber_index_new(void);
// The windows it was given to may still use it.
void fiber_index_free(FiberIndex*);
void fiber_index_set_tabs(FiberIndex*, const FiberUiTab* tabs, size_t count);
// Of the page in the tab, or empty for none.
void fiber_index_set_page_text(FiberIndex*, int32_t tab, const char* text);
// Most recent first.
void fiber_index_set_restorables(FiberIndex*,
                                 const FiberUiRestorable* restorables,
                                 size_t count);

void fiber_ui_set_index(FiberUi*, FiberIndex* index);
// For the palette, if it's open. `is_text` is for when only a page's text did.
void fiber_ui_index_changed(FiberUi*, bool is_text);

// What the palette can do.
enum {
  FIBER_UI_NEW_TAB_COMMAND,
  FIBER_UI_PRINT_COMMAND,
  FIBER_UI_KEY_PASSTHROUGH_COMMAND,
  FIBER_UI_NEW_WINDOW_COMMAND,
  FIBER_UI_NEW_INCOGNITO_WINDOW_COMMAND,
  FIBER_UI_SAVE_PAGE_COMMAND,
  FIBER_UI_HISTORY_COMMAND,
  FIBER_UI_DOWNLOADS_COMMAND,
  FIBER_UI_BOOKMARKS_COMMAND,
  FIBER_UI_EXTENSIONS_COMMAND,
  FIBER_UI_DELETE_DATA_COMMAND,
  FIBER_UI_SWITCH_PROFILE_COMMAND,
  FIBER_UI_SETTINGS_COMMAND,
};

// `commands` has a bit for each that can run now: 1 << FIBER_UI_PRINT_COMMAND.
void fiber_ui_set_commands(FiberUi*, int commands);

// The next thing the user did, if any. Its strings last until the next call.
bool fiber_ui_take_event(FiberUi*, FiberUiEvent* event);

#ifdef __cplusplus
}
#endif

#endif  // FIBER_UI_H_
