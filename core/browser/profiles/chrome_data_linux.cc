#include "fiber/browser/profiles/chrome_data.h"

#include <signal.h>

#include <memory>

#include "base/environment.h"
#include "base/files/file_util.h"
#include "base/functional/bind.h"
#include "base/nix/xdg_util.h"
#include "base/process/process_handle.h"
#include "base/strings/string_number_conversions.h"
#include "base/strings/string_split.h"
#include "chrome/common/chrome_constants.h"
#include "components/os_crypt/async/common/encryptor.h"

namespace fiber {

std::vector<ChromeInstall> ChromeInstalls() {
  std::unique_ptr<base::Environment> env = base::Environment::Create();
  const base::FilePath config = base::nix::GetXDGDirectory(
      env.get(), base::nix::kXdgConfigHomeEnvVar, base::nix::kDotConfigDir);
  return {{.name = u"Chrome", .user_data_dir = config.Append("google-chrome")},
          {.name = u"Chromium", .user_data_dir = config.Append("chromium")}};
}

bool IsChromeRunning(const base::FilePath& user_data_dir) {
  // A link to nowhere, named for its host and process (process_singleton.h).
  base::FilePath lock;
  base::ProcessId pid;
  if (!base::ReadSymbolicLink(
          user_data_dir.Append(chrome::kSingletonLockFilename), &lock)) {
    return false;
  }
  const auto name = base::RSplitStringOnce(lock.value(), '-');
  return name && base::StringToInt(name->second, &pid) && kill(pid, 0) == 0;
}

// Fiber's own encryptor has the key for when there's no keyring, the same in
// Chrome and Chromium, and Chromium's in the keyring, whose name is Fiber's
// too. It doesn't have Chrome's in the keyring, so it can't decrypt with that.
ChromeDecryptor GetChromeDecryptor(
    scoped_refptr<os_crypt_async::Encryptor> encryptor) {
  return base::BindRepeating(
      [](const scoped_refptr<os_crypt_async::Encryptor>& encryptor,
         base::span<const uint8_t> value) {
        return encryptor->DecryptData(value);
      },
      std::move(encryptor));
}

}  // namespace fiber
