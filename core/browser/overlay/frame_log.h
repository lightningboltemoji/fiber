#ifndef FIBER_BROWSER_OVERLAY_FRAME_LOG_H_
#define FIBER_BROWSER_OVERLAY_FRAME_LOG_H_

#include <map>
#include <memory>
#include <string>
#include <vector>

#include "base/files/file_path.h"
#include "base/memory/raw_ptr.h"
#include "base/time/time.h"
#include "fiber/frontend/fiber_ui.h"

namespace fiber {

// Logs how smoothly the UI and the pages it moves do so, for each time that
// something does, as `--fiber-frame-log=<path>` asks for.
class FrameLog {
 public:
  // Counts what's done meanwhile as `what`, which may hold up a frame.
  class Other {
   public:
    // `log` may be null.
    Other(FrameLog* log, std::string what);
    Other(const Other&) = delete;
    Other& operator=(const Other&) = delete;
    ~Other();

   private:
    const raw_ptr<FrameLog> log_;
    const std::string what_;
    const base::TimeTicks start_;
  };

  // Null unless it's asked for.
  static std::unique_ptr<FrameLog> Create();
  explicit FrameLog(base::FilePath path);
  FrameLog(const FrameLog&) = delete;
  FrameLog& operator=(const FrameLog&) = delete;
  ~FrameLog();

  // Around each frame, which the display asked for at `due`.
  void Begin(base::TimeTicks due);
  void End(FiberUiFrame frame);
  // The platform is through with what the last one changed.
  void DidCommit();

 private:
  struct Frame {
    base::TimeTicks due;
    base::TimeTicks start;
    base::TimeTicks drawn;
    base::TimeTicks end;
    FiberUiFrame result;
  };
  struct Work {
    int count = 0;
    base::TimeDelta total;
    base::TimeDelta most;
  };

  // Nothing moves any more: logs the frames since something began to.
  void Stop();

  const base::FilePath path_;
  const base::TimeTicks opened_ = base::TimeTicks::Now();
  base::TimeTicks due_;
  base::TimeTicks start_;
  std::vector<Frame> frames_;
  std::map<std::string, Work> others_;
};

}  // namespace fiber

#endif  // FIBER_BROWSER_OVERLAY_FRAME_LOG_H_
