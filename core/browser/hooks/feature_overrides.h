#ifndef FIBER_BROWSER_HOOKS_FEATURE_OVERRIDES_H_
#define FIBER_BROWSER_HOOKS_FEATURE_OVERRIDES_H_

#include <vector>

#include "base/feature_list.h"

namespace fiber {

// Fiber's feature defaults, outranking field trials but not command-line flags.
// Called from ChromeFeatureListCreator::GetExtraFeatureOverrides().
void AddFeatureOverrides(
    std::vector<base::FeatureList::FeatureOverrideInfo>& overrides);

}  // namespace fiber

#endif  // FIBER_BROWSER_HOOKS_FEATURE_OVERRIDES_H_
