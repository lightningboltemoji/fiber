#include "fiber/browser/downloads/file_icon.h"

#import <AppKit/AppKit.h>
#import <UniformTypeIdentifiers/UniformTypeIdentifiers.h>

#include <string>

#include "base/apple/foundation_util.h"
#include "base/containers/lru_cache.h"
#include "base/no_destructor.h"
#include "base/strings/sys_string_conversions.h"
#include "fiber/browser/downloads/download_state.h"
#include "ui/gfx/image/image_skia.h"
#include "ui/gfx/image/image_skia_util_mac.h"

namespace fiber {

namespace {

// As large as the list has them.
constexpr NSSize kSize = {32, 32};
constexpr size_t kCached = 64;

}  // namespace

gfx::Image GetFileIcon(const DownloadState& download) {
  static base::NoDestructor<base::LRUCache<std::string, gfx::Image>> cache(
      kCached);
  const bool has_file =
      download.status == DownloadStatus::kComplete && !download.file_missing;
  NSString* extension =
      base::SysUTF16ToNSString(download.file_name).pathExtension;
  const std::string key =
      has_file ? download.path.value() : base::SysNSStringToUTF8(extension);
  if (const auto cached = cache->Get(key); cached != cache->end()) {
    return cached->second;
  }
  NSWorkspace* workspace = NSWorkspace.sharedWorkspace;
  NSImage* icon =
      has_file
          ? [workspace
                iconForFile:base::apple::FilePathToNSString(download.path)]
          : [workspace
                iconForContentType:[UTType typeWithFilenameExtension:extension]
                                       ?: UTTypeData];
  return cache
      ->Put(key, gfx::Image(gfx::ImageSkiaFromResizedNSImage(icon, kSize)))
      ->second;
}

}  // namespace fiber
