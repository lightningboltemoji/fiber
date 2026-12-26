#include "fiber/browser/hooks/desktop_settings_linux.h"

#include <stdint.h>

#include <map>
#include <memory>
#include <optional>
#include <string>
#include <tuple>
#include <utility>
#include <vector>

#include "base/functional/bind.h"
#include "base/functional/callback_helpers.h"
#include "base/memory/ref_counted.h"
#include "base/memory/scoped_refptr.h"
#include "base/no_destructor.h"
#include "base/synchronization/lock.h"
#include "base/task/bind_post_task.h"
#include "base/task/sequenced_task_runner.h"
#include "components/dbus/thread_linux/dbus_thread_linux.h"
#include "components/dbus/utils/read_message.h"
#include "components/dbus/utils/variant.h"
#include "content/public/browser/render_view_host.h"
#include "content/public/browser/render_widget_host.h"
#include "content/public/browser/render_widget_host_iterator.h"
#include "content/public/browser/web_contents.h"
#include "dbus/bus.h"
#include "dbus/message.h"
#include "dbus/object_path.h"
#include "dbus/object_proxy.h"
#include "ui/gfx/animation/animation.h"
#include "ui/native_theme/native_theme.h"
#include "ui/native_theme/os_settings_provider.h"

namespace fiber {

namespace {

constexpr char kService[] = "org.freedesktop.portal.Desktop";
constexpr char kPath[] = "/org/freedesktop/portal/desktop";
constexpr char kInterface[] = "org.freedesktop.portal.Settings";
constexpr char kAppearance[] = "org.freedesktop.appearance";
// Where older portals say whether to animate.
constexpr char kGnome[] = "org.gnome.desktop.interface";
constexpr int kTimeoutMs = 2000;

using Namespace = std::map<std::string, dbus_utils::Variant>;

struct Settings {
  ui::NativeTheme::PreferredColorScheme color_scheme =
      ui::NativeTheme::PreferredColorScheme::kNoPreference;
  ui::NativeTheme::PreferredContrast contrast =
      ui::NativeTheme::PreferredContrast::kNoPreference;
  bool reduced_motion = false;
};

// They're read on D-Bus's thread, for the first window to have them though the
// main thread is busy until it shows.
class LatestSettings : public base::RefCountedThreadSafe<LatestSettings> {
 public:
  Settings Get() const {
    base::AutoLock hold(lock_);
    return settings_;
  }
  void Set(const Settings& settings) {
    base::AutoLock hold(lock_);
    settings_ = settings;
  }

 private:
  friend class base::RefCountedThreadSafe<LatestSettings>;
  ~LatestSettings() = default;

  mutable base::Lock lock_;
  Settings settings_ GUARDED_BY(lock_);
};

template <typename T>
std::optional<T> Take(Namespace& from, const std::string& key) {
  auto it = from.find(key);
  return it != from.end() ? std::move(it->second).Take<T>() : std::nullopt;
}

Settings ToSettings(std::map<std::string, Namespace> read) {
  Settings settings;
  Namespace& appearance = read[kAppearance];
  // As the portal numbers them.
  switch (Take<uint32_t>(appearance, "color-scheme").value_or(0)) {
    case 1:
      settings.color_scheme = ui::NativeTheme::PreferredColorScheme::kDark;
      break;
    case 2:
      settings.color_scheme = ui::NativeTheme::PreferredColorScheme::kLight;
      break;
  }
  if (Take<uint32_t>(appearance, "contrast") == 1u) {
    settings.contrast = ui::NativeTheme::PreferredContrast::kMore;
  }
  const auto motion = Take<uint32_t>(appearance, "reduced-motion");
  settings.reduced_motion =
      motion ? *motion == 1
             : !Take<bool>(read[kGnome], "enable-animations").value_or(true);
  return settings;
}

void Read(scoped_refptr<dbus::ObjectProxy> portal,
          scoped_refptr<LatestSettings> latest,
          base::OnceClosure done) {
  dbus::MethodCall call(kInterface, "ReadAll");
  dbus::MessageWriter(&call).AppendArrayOfStrings({kAppearance, kGnome});
  auto response = portal->CallMethodAndBlock(&call, kTimeoutMs);
  if (!response.has_value() || !*response) {
    return;
  }
  auto read = dbus_utils::internal::ReadMessage<
      std::tuple<std::map<std::string, Namespace>>>(**response);
  if (read.has_value()) {
    latest->Set(ToSettings(std::move(std::get<0>(*read))));
    std::move(done).Run();
  }
}

class DesktopSettings : public ui::OsSettingsProvider {
 public:
  DesktopSettings()
      : bus_(dbus_thread_linux::GetSharedSessionBus()),
        portal_(bus_->GetObjectProxy(kService, dbus::ObjectPath(kPath))),
        latest_(base::MakeRefCounted<LatestSettings>()) {
    Update();
    portal_->ConnectToSignal(
        kInterface, "SettingChanged",
        base::BindRepeating(&DesktopSettings::OnSettingChanged,
                            base::Unretained(this)),
        base::DoNothing());
  }

  // ui::OsSettingsProvider:
  ui::NativeTheme::PreferredColorScheme PreferredColorScheme() const override {
    return latest_->Get().color_scheme;
  }
  ui::NativeTheme::PreferredContrast PreferredContrast() const override {
    return latest_->Get().contrast;
  }

 private:
  void OnSettingChanged(dbus::Signal* signal) {
    std::string space;
    if (dbus::MessageReader(signal).PopString(&space) &&
        (space == kAppearance || space == kGnome)) {
      Update();
    }
  }

  void Update() {
    bus_->GetDBusTaskRunner()->PostTask(
        FROM_HERE,
        base::BindOnce(&Read, portal_, latest_,
                       base::BindPostTaskToCurrentDefault(base::BindOnce(
                           &DesktopSettings::OnRead, base::Unretained(this)))));
  }

  void OnRead() {
    const bool animates = !latest_->Get().reduced_motion;
    if (std::exchange(animates_, animates) != animates) {
      gfx::Animation::SetAnimationsEnabled(animates);
      TellPages();
    }
    NotifyOnSettingsChanged();
  }

  // Which hear of the rest from ui::NativeTheme.
  void TellPages() {
    std::unique_ptr<content::RenderWidgetHostIterator> widgets(
        content::RenderWidgetHost::GetRenderWidgetHosts());
    while (content::RenderWidgetHost* widget = widgets->GetNextHost()) {
      content::RenderViewHost* view = content::RenderViewHost::From(widget);
      content::WebContents* contents =
          view ? content::WebContents::FromRenderViewHost(view) : nullptr;
      if (contents) {
        contents->NotifyPreferencesChanged();
      }
    }
  }

  const scoped_refptr<dbus::Bus> bus_;
  const scoped_refptr<dbus::ObjectProxy> portal_;
  const scoped_refptr<LatestSettings> latest_;
  bool animates_ = true;
};

}  // namespace

void FollowDesktopSettings() {
  static base::NoDestructor<DesktopSettings> settings;
}

}  // namespace fiber
