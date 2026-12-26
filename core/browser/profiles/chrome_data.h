#ifndef FIBER_BROWSER_PROFILES_CHROME_DATA_H_
#define FIBER_BROWSER_PROFILES_CHROME_DATA_H_

#include <stdint.h>

#include <optional>
#include <string>
#include <vector>

#include "base/containers/span.h"
#include "base/files/file_path.h"
#include "base/functional/callback.h"
#include "base/memory/scoped_refptr.h"

namespace os_crypt_async {
class Encryptor;
}

// What chrome_import.cc needs of the platform.
namespace fiber {

struct ChromeInstall {
  // Like "Chrome".
  std::u16string name;
  // Which may not exist.
  base::FilePath user_data_dir;
};

std::vector<ChromeInstall> ChromeInstalls();

bool IsChromeRunning(const base::FilePath& user_data_dir);

// Gives what Chrome encrypted, or nullopt if it can't be.
using ChromeDecryptor = base::RepeatingCallback<std::optional<std::string>(
    base::span<const uint8_t> value)>;

// Null if the user doesn't give access, which this waits for. `encryptor` is
// Fiber's own.
ChromeDecryptor GetChromeDecryptor(
    scoped_refptr<os_crypt_async::Encryptor> encryptor);

}  // namespace fiber

#endif  // FIBER_BROWSER_PROFILES_CHROME_DATA_H_
