#include "fiber/browser/overlay/frame_log.h"

#include <algorithm>
#include <string>
#include <utility>

#include "base/command_line.h"
#include "base/files/file_util.h"
#include "base/functional/bind.h"
#include "base/functional/callback_helpers.h"
#include "base/strings/stringprintf.h"
#include "base/task/thread_pool.h"

namespace fiber {

namespace {

constexpr char kFrameLog[] = "fiber-frame-log";
// Fewer than these say nothing of how smooth they are.
constexpr size_t kLeastFrames = 8;

double Ms(base::TimeDelta time) {
  return time.InMillisecondsF();
}

void Append(const base::FilePath& path, const std::string& line) {
  if (!base::PathExists(path)) {
    base::WriteFile(path, "");
  }
  base::AppendToFile(path, line);
}

}  // namespace

// static
std::unique_ptr<FrameLog> FrameLog::Create() {
  const base::FilePath path =
      base::CommandLine::ForCurrentProcess()->GetSwitchValuePath(kFrameLog);
  return path.empty() ? nullptr : std::make_unique<FrameLog>(path);
}

FrameLog::Other::Other(FrameLog* log, std::string what)
    : log_(log), what_(std::move(what)), start_(base::TimeTicks::Now()) {}

FrameLog::Other::~Other() {
  if (!log_) {
    return;
  }
  const base::TimeDelta time = base::TimeTicks::Now() - start_;
  Work& work = log_->others_[what_];
  ++work.count;
  work.total += time;
  work.most = std::max(work.most, time);
}

FrameLog::FrameLog(base::FilePath path) : path_(std::move(path)) {}

FrameLog::~FrameLog() = default;

void FrameLog::Begin(base::TimeTicks due) {
  due_ = due;
  start_ = base::TimeTicks::Now();
}

void FrameLog::End(FiberUiFrame result) {
  if (result == FIBER_UI_SAME) {
    // Only waiting to see whether anything else does move.
    Stop();
    return;
  }
  const base::TimeTicks now = base::TimeTicks::Now();
  frames_.push_back({due_, start_, now, now, result});
}

void FrameLog::DidCommit() {
  if (!frames_.empty() && frames_.back().start == start_) {
    frames_.back().end = base::TimeTicks::Now();
  }
}

void FrameLog::Stop() {
  const std::vector<Frame> frames = std::exchange(frames_, {});
  const std::map<std::string, Work> others = std::exchange(others_, {});
  if (frames.size() < kLeastFrames) {
    return;
  }
  std::vector<base::TimeDelta> gaps;
  for (size_t i = 1; i < frames.size(); ++i) {
    gaps.push_back(frames[i].due - frames[i - 1].due);
  }
  std::vector<base::TimeDelta> sorted = gaps;
  std::ranges::sort(sorted);
  const base::TimeDelta usual = sorted[sorted.size() / 2];
  // What the display went without, and those it had, but maybe too late: once
  // more than half of its time was gone.
  int missed = 0, late = 0;
  base::TimeDelta latest, most, most_committing;
  std::string which;
  for (size_t i = 0; i < frames.size(); ++i) {
    const Frame& frame = frames[i];
    const base::TimeDelta done = frame.end - frame.due;
    latest = std::max(latest, done);
    most = std::max(most, frame.end - frame.start);
    most_committing = std::max(most_committing, frame.end - frame.drawn);
    late += done > usual / 2;
    if (i > 0 && gaps[i - 1] > usual * 1.5) {
      const int without = static_cast<int>(gaps[i - 1] / usual + 0.5) - 1;
      missed += without;
      base::StringAppendF(&which, " #%zu:%d", i, without);
    }
  }
  auto count = [&frames](FiberUiFrame result) {
    return static_cast<int>(std::ranges::count(frames, result, &Frame::result));
  };
  std::string line = base::StringPrintf(
      "at %6.1f s: %4zu frames in %5.0f ms, one each %.2f; %d missed, %d late, "
      "the latest "
      "done after %.1f; %d drawn, %d only moved, %d waited; most work %.1f, "
      "committing %.1f;",
      (frames.front().start - opened_).InSecondsF(), frames.size(),
      Ms(frames.back().due - frames.front().due), Ms(usual), missed, late,
      Ms(latest), count(FIBER_UI_DREW), count(FIBER_UI_MOVED),
      count(FIBER_UI_WAITS), Ms(most), Ms(most_committing));
  for (const auto& [what, work] : others) {
    base::StringAppendF(&line, " %s %d x %.1f, most %.1f;", what.c_str(),
                        work.count, Ms(work.total / work.count), Ms(work.most));
  }
  line += (which.empty() ? "" : " missed" + which) + "\n";
  base::ThreadPool::PostTask(FROM_HERE, {base::MayBlock()},
                             base::BindOnce(&Append, path_, line));
}

}  // namespace fiber
