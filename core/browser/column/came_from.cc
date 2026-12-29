#include "fiber/browser/column/came_from.h"

#include "base/time/time.h"
#include "chrome/browser/ui/tabs/tab_strip_model.h"
#include "components/tabs/public/tab_interface.h"
#include "content/public/browser/web_contents.h"
#include "content/public/browser/web_contents_user_data.h"
#include "fiber/browser/peek/tab_peek.h"
#include "fiber/browser/split/tab_split.h"
#include "ui/gfx/range/range.h"

namespace fiber {

namespace {

class CameFromData : public content::WebContentsUserData<CameFromData> {
 public:
  ~CameFromData() override = default;

  tabs::TabHandle from;
  // The tab whose page opened it, until the user goes to it.
  tabs::TabHandle opener;
  // When the user was last on it, if its page has only shown since.
  std::optional<base::Time> used;

 private:
  friend WebContentsUserData;

  explicit CameFromData(content::WebContents* contents)
      : WebContentsUserData(*contents) {}

  WEB_CONTENTS_USER_DATA_KEY_DECL();
};

WEB_CONTENTS_USER_DATA_KEY_IMPL(CameFromData);

CameFromData& DataFor(content::WebContents* contents) {
  CameFromData::CreateForWebContents(contents);
  return *CameFromData::FromWebContents(contents);
}

}  // namespace

void DidGoToTab(tabs::TabInterface* tab, tabs::TabInterface* from) {
  CameFromData& data = DataFor(tab->GetContents());
  data.from = from ? from->GetHandle() : tabs::TabHandle();
  data.opener = tabs::TabHandle();
  data.used.reset();
}

void WillOnlyShow(content::WebContents* contents) {
  DataFor(contents).used = LastUsed(contents);
}

base::Time LastUsed(content::WebContents* contents) {
  const CameFromData* data = CameFromData::FromWebContents(contents);
  return data && data->used ? *data->used : contents->GetLastActiveTime();
}

void DidOpenBehind(tabs::TabInterface* tab, tabs::TabInterface* opener) {
  DataFor(tab->GetContents()).opener = opener->GetHandle();
}

tabs::TabInterface* TabCameFrom(const TabStripModel& model,
                                tabs::TabInterface* tab) {
  CameFromData* data =
      tab ? CameFromData::FromWebContents(tab->GetContents()) : nullptr;
  tabs::TabInterface* from = data ? data->from.Get() : nullptr;
  return from && model.GetIndexOfTab(from) != TabStripModel::kNoTab ? from
                                                                    : nullptr;
}

std::optional<int> TabToGoBackTo(const TabStripModel& model,
                                 const gfx::Range& closing) {
  auto closes = [&closing](int index) {
    return closing.Contains(gfx::Range(index));
  };
  if (!closes(model.active_index())) {
    return std::nullopt;
  }
  // Chrome's own openers don't say: by now it has made the closing tab's those
  // of the tabs that one opened.
  for (int i = 0; i < model.count(); ++i) {
    CameFromData* data =
        CameFromData::FromWebContents(model.GetWebContentsAt(i));
    if (data && !closes(i) &&
        data->opener == model.GetActiveTab()->GetHandle()) {
      return i;
    }
  }
  tabs::TabInterface* from = TabCameFrom(model, model.GetActiveTab());
  // The split's right tab stays where it is.
  if (!from || from == KeptTab(model)) {
    return std::nullopt;
  }
  const int index = model.GetIndexOfTab(ShownTab(model, from));
  return closes(index) ? std::nullopt : std::optional(index);
}

}  // namespace fiber
