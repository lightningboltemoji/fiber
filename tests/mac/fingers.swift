// fingers DX DY [STEPS] [--hold]: scrolls as two fingers on a touchpad do, from where the pointer is,
// by that many points in that many events, and lifts them unless it's to hold.
import CoreGraphics
import Foundation

let numbers = CommandLine.arguments.dropFirst().compactMap(Double.init)
let holds = CommandLine.arguments.contains("--hold")
let (dx, dy) = (numbers[0], numbers[1])
let steps = numbers.count > 2 ? Int(numbers[2]) : 20

func post(_ x: Double, _ y: Double, phase: CGScrollPhase) {
  let event = CGEvent(
    scrollWheelEvent2Source: nil, units: .pixel, wheelCount: 2, wheel1: Int32(y.rounded()),
    wheel2: Int32(x.rounded()), wheel3: 0)!
  event.setIntegerValueField(.scrollWheelEventIsContinuous, value: 1)
  event.setIntegerValueField(.scrollWheelEventScrollPhase, value: Int64(phase.rawValue))
  event.post(tap: .cghidEventTap)
  usleep(12_000)
}

post(0, 0, phase: .began)
for _ in 0..<steps {
  post(dx / Double(steps), dy / Double(steps), phase: .changed)
}
if !holds {
  post(0, 0, phase: .ended)
}
