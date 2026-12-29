#ifndef FIBER_BROWSER_COLUMN_COLUMN_MOVE_H_
#define FIBER_BROWSER_COLUMN_COLUMN_MOVE_H_

#include <cstdint>

#include "fiber/frontend/fiber_ui.h"

namespace fiber {

// How the window went from one tab's page to another's: what
// fiber_ui_move_column() goes by.
struct ColumnMove {
  // FIBER_UI_SWITCHED on.
  int how = FIBER_UI_SWITCHED;
  // Whether that's further down the column (see .agents/COLUMN.md).
  bool is_down = false;
  int32_t left_from = 0;
  int pin = -1;
  int left_pin = -1;
};

}  // namespace fiber

#endif  // FIBER_BROWSER_COLUMN_COLUMN_MOVE_H_
