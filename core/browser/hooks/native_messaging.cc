#include "fiber/browser/hooks/native_messaging.h"

#include <vector>

#include "base/files/file_util.h"
#include "base/path_service.h"
#include "build/build_config.h"
#include "chrome/common/chrome_paths.h"
#include "fiber/browser/profiles/chrome_data.h"

namespace fiber {

namespace {

#if BUILDFLAG(IS_MAC)
constexpr char kChromeHosts[] = "/Library/Google/Chrome/NativeMessagingHosts";
#else
constexpr char kChromeHosts[] = "/etc/opt/chrome/native-messaging-hosts";
#endif

}  // namespace

base::FilePath FindNativeMessagingManifest(const std::string& host_name,
                                           bool allow_user_level_hosts) {
  // As in Chrome, a user's hosts come before the system's.
  std::vector<base::FilePath> dirs;
  base::FilePath dir;
  if (allow_user_level_hosts) {
    if (base::PathService::Get(chrome::DIR_USER_NATIVE_MESSAGING, &dir)) {
      dirs.push_back(dir);
    }
    for (const ChromeInstall& chrome : ChromeInstalls()) {
      dirs.push_back(chrome.user_data_dir.Append("NativeMessagingHosts"));
    }
  }
  // Chromium's.
  if (base::PathService::Get(chrome::DIR_NATIVE_MESSAGING, &dir)) {
    dirs.push_back(dir);
  }
  dirs.emplace_back(kChromeHosts);

  for (const base::FilePath& host_dir : dirs) {
    base::FilePath path = host_dir.Append(host_name + ".json");
    if (base::PathExists(path)) {
      return path;
    }
  }
  return base::FilePath();
}

}  // namespace fiber
