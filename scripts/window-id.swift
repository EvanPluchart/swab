import CoreGraphics
import Foundation

let owner = (CommandLine.arguments.count > 1 ? CommandLine.arguments[1] : "swab").lowercased()
let onlyPid = CommandLine.arguments.count > 2 ? Int(CommandLine.arguments[2]) : nil
let windows = CGWindowListCopyWindowInfo([.optionAll], kCGNullWindowID) as? [[String: Any]] ?? []

var best: (id: Int, rank: (Int, Double))?
for window in windows {
    let name = (window[kCGWindowOwnerName as String] as? String ?? "").lowercased()
    let layer = window[kCGWindowLayer as String] as? Int ?? -1
    guard name == owner, layer >= 0 else { continue }

    let ownerPid = window[kCGWindowOwnerPID as String] as? Int
    if let onlyPid, ownerPid != onlyPid { continue }

    let bounds = window[kCGWindowBounds as String] as? [String: Double] ?? [:]
    let area = (bounds["Width"] ?? 0) * (bounds["Height"] ?? 0)
    let onScreen = (window[kCGWindowIsOnscreen as String] as? Bool) ?? false
    guard onScreen else { continue }

    let id = window[kCGWindowNumber as String] as? Int ?? 0
    let rank = (onScreen ? 1 : 0, area)
    if let current = best, current.rank >= rank { continue }
    best = (id, rank)
}

if let best {
    print(best.id)
} else {
    FileHandle.standardError.write("no window owned by \(owner)\n".data(using: .utf8)!)
    exit(1)
}
