#ifndef FIBER_BROWSER_OVERLAY_UI_LIBRARY_H_
#define FIBER_BROWSER_OVERLAY_UI_LIBRARY_H_

#include "build/build_config.h"
#include "fiber/frontend/fiber_ui.h"

namespace fiber {

// libfiber_ui's functions, which aren't linked so that Rust's standard library
// there and Chromium's stay apart.
struct UiLibrary {
#if BUILDFLAG(IS_MAC)
#define FIBER_UI_PLATFORM_FUNCTIONS(F) \
  F(fiber_ui_clear)                    \
  F(fiber_ui_moves_apart)
#else
#define FIBER_UI_PLATFORM_FUNCTIONS(F) F(fiber_ui_add_buffer)
#endif
#define FIBER_UI_FUNCTIONS(F)       \
  FIBER_UI_PLATFORM_FUNCTIONS(F)    \
  F(fiber_ui_new)                   \
  F(fiber_ui_free)                  \
  F(fiber_ui_run_tasks)             \
  F(fiber_ui_has_lost_gpu)          \
  F(fiber_ui_set_size)              \
  F(fiber_ui_set_reduced_motion)    \
  F(fiber_ui_set_accent)            \
  F(fiber_ui_set_active)            \
  F(fiber_ui_set_alone)             \
  F(fiber_ui_set_split_sides)       \
  F(fiber_ui_set_prompt_downloads)  \
  F(fiber_ui_typed_text)            \
  F(fiber_ui_select)                \
  F(fiber_ui_frame)                 \
  F(fiber_ui_panels)                \
  F(fiber_ui_shades)                \
  F(fiber_ui_mouse)                 \
  F(fiber_ui_key)                   \
  F(fiber_ui_scroll)                \
  F(fiber_ui_set_alt)               \
  F(fiber_ui_compose)               \
  F(fiber_ui_commit)                \
  F(fiber_ui_caret)                 \
  F(fiber_ui_nodes)                 \
  F(fiber_ui_press_node)            \
  F(fiber_ui_show)                  \
  F(fiber_ui_shows_anything)        \
  F(fiber_ui_set_page)              \
  F(fiber_ui_set_address_bar)       \
  F(fiber_ui_set_loading)           \
  F(fiber_ui_set_status)            \
  F(fiber_ui_point_at_page)         \
  F(fiber_ui_set_text)              \
  F(fiber_ui_set_keyword)           \
  F(fiber_ui_set_suggestions)       \
  F(fiber_ui_set_selected)          \
  F(fiber_ui_set_tabs)              \
  F(fiber_ui_set_pins)              \
  F(fiber_ui_set_split)             \
  F(fiber_ui_set_shelves)           \
  F(fiber_ui_set_incognito)         \
  F(fiber_ui_set_downloads)         \
  F(fiber_ui_show_downloads)        \
  F(fiber_ui_show_prompt)           \
  F(fiber_ui_close_prompt)          \
  F(fiber_ui_shown_prompt)          \
  F(fiber_ui_prompt_field)          \
  F(fiber_ui_prompt_checked)        \
  F(fiber_ui_prompt_choice)         \
  F(fiber_ui_types_password)        \
  F(fiber_ui_set_active_tab)        \
  F(fiber_ui_set_focused)           \
  F(fiber_ui_show_find)             \
  F(fiber_ui_focus_find)            \
  F(fiber_ui_finds)                 \
  F(fiber_ui_set_find_text)         \
  F(fiber_ui_set_matches)           \
  F(fiber_ui_selected_text)         \
  F(fiber_ui_show_menu)             \
  F(fiber_ui_update_menu_item)      \
  F(fiber_ui_close_menu)            \
  F(fiber_ui_say_again)             \
  F(fiber_ui_says_again)            \
  F(fiber_ui_show_opened_tab)       \
  F(fiber_ui_show_passthrough)      \
  F(fiber_ui_hold_escape)           \
  F(fiber_ui_lists_tabs)            \
  F(fiber_ui_set_stand_in)          \
  F(fiber_ui_has_panel)             \
  F(fiber_ui_set_extensions)        \
  F(fiber_ui_show_extensions)       \
  F(fiber_ui_set_popup)             \
  F(fiber_ui_popup)                 \
  F(fiber_ui_set_extension_window)  \
  F(fiber_ui_show_extension_window) \
  F(fiber_ui_extension_window)      \
  F(fiber_ui_set_peek)              \
  F(fiber_ui_set_index)             \
  F(fiber_ui_index_changed)         \
  F(fiber_ui_set_commands)          \
  F(fiber_draw_page_icon)           \
  F(fiber_index_new)                \
  F(fiber_index_free)               \
  F(fiber_index_set_tabs)           \
  F(fiber_index_set_page_text)      \
  F(fiber_index_set_restorables)    \
  F(fiber_ui_set_avatars)           \
  F(fiber_ui_set_profiles)          \
  F(fiber_ui_set_import_sources)    \
  F(fiber_ui_set_import_state)      \
  F(fiber_ui_set_peek_snapshot)     \
  F(fiber_ui_peek)                  \
  F(fiber_ui_begin_swipe)           \
  F(fiber_ui_set_swipe_pages)       \
  F(fiber_ui_fingers_moved)         \
  F(fiber_ui_fingers_lifted)        \
  F(fiber_ui_end_swipe)             \
  F(fiber_ui_swipe)                 \
  F(fiber_ui_set_peeks)             \
  F(fiber_ui_move_column)           \
  F(fiber_ui_stop_column)           \
  F(fiber_ui_set_new_tab_from)      \
  F(fiber_ui_column)                \
  F(fiber_ui_back)                  \
  F(fiber_ui_cards)                 \
  F(fiber_ui_backdrop)              \
  F(fiber_ui_card_share)            \
  F(fiber_ui_near_tabs)             \
  F(fiber_ui_set_page_drawn)        \
  F(fiber_ui_keep_page)             \
  F(fiber_ui_get_tabs_ready)        \
  F(fiber_ui_hold_tabs)             \
  F(fiber_ui_step_held_tabs)        \
  F(fiber_ui_let_go_of_tabs)        \
  F(fiber_ui_finish_tabs)           \
  F(fiber_ui_cursor)                \
  F(fiber_ui_take_event)
#define DECLARE(name) decltype(&::name) name = nullptr;
  FIBER_UI_FUNCTIONS(DECLARE)
#undef DECLARE
};

// Null if it couldn't be loaded.
UiLibrary* Lib();

}  // namespace fiber

#endif  // FIBER_BROWSER_OVERLAY_UI_LIBRARY_H_
