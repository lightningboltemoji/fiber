#include "fiber/browser/overlay/ui_library.h"

#include <dlfcn.h>

#include "base/base_paths.h"
#include "base/command_line.h"
#include "base/files/file_path.h"
#include "base/logging.h"
#include "base/path_service.h"
#include "build/build_config.h"

#if BUILDFLAG(IS_MAC)
#include "base/apple/bundle_locations.h"
#endif

namespace fiber {

namespace {

// Where the library is, if not where DefaultPath() has it.
constexpr char kFiberUiSwitch[] = "fiber-ui";

base::FilePath DefaultPath() {
#if BUILDFLAG(IS_MAC)
  return base::apple::FrameworkBundlePath().Append(
      "Libraries/libfiber_ui.dylib");
#else
  return base::PathService::CheckedGet(base::DIR_EXE).Append("libfiber_ui.so");
#endif
}

bool Load(const base::FilePath& path, UiLibrary& loaded) {
  void* library = dlopen(path.value().c_str(), RTLD_NOW | RTLD_LOCAL);
  if (!library) {
    LOG(ERROR) << "fiber: " << dlerror();
    return false;
  }
#define LOAD(name)                                                    \
  loaded.name =                                                       \
      reinterpret_cast<decltype(loaded.name)>(dlsym(library, #name)); \
  if (!loaded.name) {                                                 \
    LOG(ERROR) << "fiber: no " #name;                                 \
    return false;                                                     \
  }
  FIBER_UI_FUNCTIONS(LOAD)
#undef LOAD
  return true;
}

}  // namespace

UiLibrary* Lib() {
  static UiLibrary* loaded = []() -> UiLibrary* {
    static UiLibrary library;
    base::FilePath path =
        base::CommandLine::ForCurrentProcess()->GetSwitchValuePath(
            kFiberUiSwitch);
    if (path.empty()) {
      path = DefaultPath();
    }
    return Load(path, library) ? &library : nullptr;
  }();
  return loaded;
}

}  // namespace fiber
