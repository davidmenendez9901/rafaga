import Foundation

/// Links shared to Ráfaga from other apps (the Share extension) wait here,
/// in the App Group both share, until the app adds them: one small file per
/// link, written whole, so the two never edit the same file.
enum SharedInbox {
  static let group = "group.dev.davidmenendez.rafaga"

  private static var folder: URL? {
    FileManager.default.containerURL(forSecurityApplicationGroupIdentifier: group)?
      .appendingPathComponent("inbox", isDirectory: true)
  }

  /// The extension: keeps `url` for the app. False if there is no App
  /// Group (an unsigned build).
  static func put(_ url: URL) -> Bool {
    guard let folder, let data = url.absoluteString.data(using: .utf8) else { return false }
    do {
      try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
      let name = String(format: "%.3f-%@", Date().timeIntervalSince1970, UUID().uuidString)
      try data.write(to: folder.appendingPathComponent(name).appendingPathExtension("link"),
        options: .atomic)
      return true
    } catch {
      return false
    }
  }

  /// The app: every waiting link, oldest first, and empties the inbox.
  static func take() -> [String] {
    guard let folder,
      let files = try? FileManager.default.contentsOfDirectory(
        at: folder, includingPropertiesForKeys: nil)
    else { return [] }
    var links: [String] = []
    for file in files.filter({ $0.pathExtension == "link" })
      .sorted(by: { $0.lastPathComponent < $1.lastPathComponent })
    {
      if let data = try? Data(contentsOf: file), let link = String(data: data, encoding: .utf8) {
        links.append(link)
      }
      try? FileManager.default.removeItem(at: file)
    }
    return links
  }
}
