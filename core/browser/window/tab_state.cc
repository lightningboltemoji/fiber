#include "fiber/browser/window/tab_state.h"

#include "base/strings/escape.h"
#include "components/favicon/content/content_favicon_driver.h"
#include "components/tabs/public/tab_interface.h"
#include "components/url_formatter/url_formatter.h"
#include "content/public/browser/web_contents.h"
#include "fiber/browser/column/came_from.h"
#include "url/third_party/mozilla/url_parse.h"

namespace fiber {

namespace {

std::u16string FormatURL(const GURL& url, url::Parsed* parsed) {
  return url_formatter::FormatUrl(
      url,
      url_formatter::kFormatUrlOmitDefaults |
          url_formatter::kFormatUrlOmitHTTPS |
          url_formatter::kFormatUrlOmitTrivialSubdomains,
      base::UnescapeRule::SPACES, parsed, nullptr, nullptr);
}

}  // namespace

TabState TabStateFor(tabs::TabInterface* tab) {
  content::WebContents* contents = tab->GetContents();
  auto* favicon_driver =
      favicon::ContentFaviconDriver::FromWebContents(contents);
  url::Parsed parsed;
  TabState state = {
      .id = tab->GetHandle().raw_value(),
      .title = contents->GetTitle(),
      .url = FormatURL(contents->GetVisibleURL(), &parsed),
      .favicon_page = contents->GetLastCommittedURL(),
      .loading = contents->ShouldShowLoadingUI(),
      .last_active_time = LastUsed(contents),
  };
  if (parsed.host.is_nonempty()) {
    state.origin_end = static_cast<size_t>(
        (parsed.port.is_valid() ? parsed.port : parsed.host).end());
  }
  if (favicon_driver && favicon_driver->FaviconIsValid()) {
    state.favicon = favicon_driver->GetFavicon();
  }
  return state;
}

std::u16string DisplayURL(const GURL& url) {
  return FormatURL(url, nullptr);
}

}  // namespace fiber
