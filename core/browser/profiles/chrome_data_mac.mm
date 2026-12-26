#include "fiber/browser/profiles/chrome_data.h"

#import <AppKit/AppKit.h>

#include <array>
#include <string_view>
#include <utility>

#include "base/apple/foundation_util.h"
#include "base/functional/bind.h"
#include "components/os_crypt/async/common/encryptor.h"
#include "crypto/aes_cbc.h"
#include "crypto/apple/keychain_v2.h"
#include "third_party/boringssl/src/include/openssl/evp.h"

namespace fiber {

namespace {

// Chrome's key to its passwords and cookies, derived from the keychain's as
// os_crypt does (keychain_key_provider.mm). The keychain asks the user first.
std::optional<std::vector<uint8_t>> ChromeKey() {
  base::expected<std::vector<uint8_t>, OSStatus> password =
      crypto::apple::KeychainV2::GetInstance().FindGenericPassword(
          "Chrome Safe Storage", "Chrome");
  if (!password.has_value() || password->empty()) {
    return std::nullopt;
  }
  constexpr std::string_view kSalt = "saltysalt";
  constexpr unsigned kIterations = 1003;
  std::vector<uint8_t> key(16);
  if (!PKCS5_PBKDF2_HMAC_SHA1(
          reinterpret_cast<const char*>(password->data()), password->size(),
          reinterpret_cast<const uint8_t*>(kSalt.data()), kSalt.size(),
          kIterations, key.size(), key.data())) {
    return std::nullopt;
  }
  return key;
}

// A value Chrome encrypted with `key`: "v10", then AES-128-CBC.
std::optional<std::string> Decrypt(const std::vector<uint8_t>& key,
                                   base::span<const uint8_t> value) {
  constexpr std::string_view kPrefix = "v10";
  if (!base::as_string_view(value).starts_with(kPrefix)) {
    return std::nullopt;
  }
  std::array<uint8_t, crypto::aes_cbc::kBlockSize> iv;
  iv.fill(' ');
  std::optional<std::vector<uint8_t>> plaintext =
      crypto::aes_cbc::Decrypt(key, iv, value.subspan(kPrefix.size()));
  if (!plaintext) {
    return std::nullopt;
  }
  return std::string(base::as_string_view(*plaintext));
}

}  // namespace

std::vector<ChromeInstall> ChromeInstalls() {
  return {{.name = u"Chrome",
           .user_data_dir = base::apple::GetUserLibraryPath()
                                .Append("Application Support")
                                .Append("Google")
                                .Append("Chrome")}};
}

bool IsChromeRunning(const base::FilePath& user_data_dir) {
  return [NSRunningApplication
             runningApplicationsWithBundleIdentifier:@"com.google.Chrome"]
             .count > 0;
}

ChromeDecryptor GetChromeDecryptor(
    scoped_refptr<os_crypt_async::Encryptor> encryptor) {
  std::optional<std::vector<uint8_t>> key = ChromeKey();
  return key ? base::BindRepeating(&Decrypt, *std::move(key))
             : ChromeDecryptor();
}

}  // namespace fiber
